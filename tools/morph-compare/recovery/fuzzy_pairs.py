"""고정 원문, 교정문과 음성 대조를 동일한 바이트 위치에서 비교한다."""

import argparse
import json
from pathlib import Path

import kolla_document_holdout as kolla
import ksl_independent_natural_errors as ksl
from kolla_consensus import read_consensus

POS = {"n": "noun", "v": "verb", "adj": "adjective", "adv": "adverb",
       "det": "determiner", "num": "numeral", "pro": "pronoun"}


def pairs(directory, previous):
    corpus = directory / "ksl"
    m2 = directory / "kolla-KoLLA_multi-refs.m2"
    sentences, corrections, _ = read_consensus(m2)
    for name, cases in [
        ("ksl", ksl.fixed_cases(corpus, previous, m2)),
        ("kolla", kolla.fixed_cases(sentences, corrections, kolla.load_groups(directory), corpus)),
    ]:
        for case, start, raw, fixed in cases:
            key = case.get("sent_id") or case["record"]
            observed = case.get("surface") or case["observed"]
            for version, text, target in [
                ("O", raw, observed), ("C", fixed, case["corrected"]), ("X", raw, observed)
            ]:
                tag, query = case["negative" if version == "X" else "query"].split(":", 1)
                end = start + len(target.encode())
                if text.encode()[start:end] != target.encode():
                    raise ValueError((name, key, version))
                core = int(case["core_scalars"] or 0)
                yield dict(id=f"{name}/{key}/{version}", text=text, query=query, pos=POS[tag],
                           expected=version != "X", gold_byte_start=start if version != "X" else None,
                           gold_byte_end=end if version != "X" else None,
                           core_end=start + len(target[:core].encode()) if core else None,
                           observed=target, corrected=case["corrected"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("previous", type=Path)
    args = parser.parse_args()
    for row in pairs(args.directory, args.previous):
        print(json.dumps(row, ensure_ascii=False))
