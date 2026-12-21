"""두 사전에서 원뜻 번호와 표기가 모두 일치하는 피동·사동 참조를 대조한다."""
import argparse
import csv
import io
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent / "python"))
from nikl_import import (
    OPENDICT_SHA256, STDICT_SHA256, file_sha256,
    normalize_headword, snapshot_members, voice_shapes,
)

from nikl_voice import VoiceIndex, senses


def read(path, standard, open_links=()):
    name, digest = ("stdict", STDICT_SHA256) if standard else ("opendict", OPENDICT_SHA256)
    if file_sha256(path) != digest:
        raise ValueError(f"{name} 판본 불일치")
    index = {}
    references = VoiceIndex(standard)
    for _, data in snapshot_members(name, path, digest, None):
        for _, item in ET.iterparse(io.BytesIO(data), events=("end",)):
            if item.tag != "item":
                continue
            for number, identifier, lemma, pos, original in senses(item, standard):
                # 우리말샘은 같은 뜻이 여러 파일에 실릴 수 있다.
                entry = identifier, lemma, pos, original
                if index.setdefault(number, entry) != entry:
                    raise ValueError(f"{name} 뜻 번호 충돌 {number}")
                if pos == "VV":
                    references.observe_reference(identifier, number, lemma, original)
            item.clear()
    edges = {}
    for _, result, _, base, written, kind, _ in references.resolved_links((), open_links):
        if base not in index or index[base][1] != normalize_headword(written)[0]:
            continue
        source_id, lemma, pos, _ = index[base]
        target_id, target, _, _ = index[result]
        key = lemma, pos, target, kind, base, result
        edges[key] = source_id, target_id
    print(name, "일반어 뜻", len(index), "정형 참조", len(references.links),
          "조사 누락 후보", len(references.incomplete_links), "해결", len(edges))
    return edges, references.links


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stdict", type=Path)
    parser.add_argument("opendict", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    opened, links = read(args.opendict, False)
    standard, _ = read(args.stdict, True, links)
    with args.output.open("x", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["원형", "품사", "결과", "관계", "원뜻", "결과뜻", "표준원형", "표준결과", "형태일치"])
        for key in sorted(standard.keys() & opened.keys()):
            writer.writerow([*key, *standard[key], int(key[2] in voice_shapes(key[0][:-1]))])


if __name__ == "__main__":
    main()
