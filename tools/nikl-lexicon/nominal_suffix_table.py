"""고정 사전 XML과 MeCab 명사 분절에서 명사 접미사 표를 생성한다."""

import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

from audit_bound_nominal_prefixes import catalog_records
from audit_bound_nominal_suffixes import aligned_mecab_nouns, noun_suffix_candidates
from nominal_boundaries import ROOT, direct_feat, entries, normalize_headword

RULES = ROOT / "data/rules"
TABLE = RULES / "stdict-nominal-suffix-components.tsv"


def role_examples(items, compounds, origins):
    examples = set()
    for entry in items:
        if direct_feat(entry, "partOfSpeech") != "접사":
            continue
        lemma = direct_feat(entry.find("Lemma"), "writtenForm")
        if direct_feat(entry, "origin") not in origins.get(lemma, ()):
            continue
        for example in entry.findall(".//SenseExample/feat[@att='example']"):
            examples.add(example.get("val").removesuffix("."))
    for row in compounds:
        if not row or row[0].startswith("#"):
            continue
        if row[8] != "Compound" or row[5] == "*":
            continue
        parts = [part.split("/", 2) for part in row[11].split("+")]
        if len(parts) < 3 or "".join(part[0] for part in parts) != row[0]:
            continue
        base, tail = parts[-2:]
        if base[1] == "NNG" and tail[1] == "XSN" and "-" + tail[0] in origins:
            examples.add(base[0] + tail[0])
    return examples


def open_reading(item):
    info = item.find("wordInfo")
    written = info.findtext("word", "")
    word, number = normalize_headword(written)
    origins = [part.text or "" for part in info.iter("original_language")]
    return (word, written.removesuffix(number), origins[-1] if origins else "",
            {tag.text for tag in item.iter("pos")}, item.findtext("target_code"))


def consistent_suffix(readings, suffix, origins, candidates):
    # 모든 동형 표제어를 확인한 뒤에만 원천 번호를 확정한다.
    matching = defaultdict(list)
    conflicts = set()
    for word, written, origin, tags, code in readings:
        if word not in candidates or " " in written:
            continue
        if (written == word.removesuffix(suffix) + "-" + suffix
                and tags == {"명사"} and origin.endswith(tuple(origins))):
            matching[word].append(code)
        else:
            conflicts.add(word)
    return matching, conflicts


def noun_readings(records, suffix, last_origins):
    for record in records:
        if record.word.endswith(suffix):
            origin = last_origins.get(record.source_id, record.origin)
            yield record.word, record.written, origin, set(record.tags), record.source_id


def generate(cache, nouns):
    records = []
    last_origins = {}
    for item in entries(cache, "stdict"):
        for record in catalog_records(item):
            records.append(record)
            if record.origin:
                parts = item.findall("word_info/original_language_info/original_language")
                if len(parts) > 1:
                    last_origins[record.source_id] = parts[-1].text or ""
    rows = {}
    for source_id in ("281809", "299654"):
        suffix, candidates = noun_suffix_candidates(records, source_id)
        for word in aligned_mecab_nouns(nouns, suffix, candidates):
            rows[word] = suffix, sorted(candidates[word])

    # 표준국어대사전의 사람·기관 접미사와 변화 접미사를 판본 내 번호로 찾는다.
    affixes = {r.source_id: r for r in records if r.tags == ("접사",) and r.written == "-" + r.word}
    person, institution, transition = (affixes[key] for key in ("254433", "252675", "379257"))
    if person.word != institution.word:
        raise ValueError("사람·기관 접미사 표기가 다릅니다.")
    origins = {person.origin, institution.origin}
    with (RULES / "attested-nominal-compound-components.csv").open(encoding="utf-8") as stream:
        examples = role_examples(entries(cache, "krdict"), csv.reader(stream), {person.written: origins})
    allowed, conflicts = consistent_suffix(
        noun_readings(records, person.word, last_origins), person.word, origins, examples
    )
    for word in aligned_mecab_nouns(nouns, person.word, allowed) - conflicts:
        rows[word] = person.word, sorted(allowed[word])

    suffix = transition.word
    candidates = {r.word for r in records if r.word.endswith(suffix)}
    found, conflicts = consistent_suffix(
        noun_readings(records, suffix, last_origins), suffix, {transition.origin}, candidates
    )
    others = (open_reading(item) for item in entries(cache, "opendict")
              if suffix in item.findtext("wordInfo/word", ""))
    _, other = consistent_suffix(others, suffix, {transition.origin}, found)
    for word in aligned_mecab_nouns(nouns, suffix, found) - conflicts - other:
        # 변화 접미사 표는 고정 XML에 나타나는 동형 표제어 순서를 보존한다.
        rows[word] = suffix, found[word]
    yield "surface\tsuffix\tstdict_ids\n"
    for word, (suffix, ids) in sorted(rows.items()):
        yield f"{word}\t{suffix}\t{'|'.join(ids)}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("nouns", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    result = "".join(generate(args.cache, args.nouns)).encode()
    if args.check:
        if result != TABLE.read_bytes():
            parser.error("명사 접미사 표가 사전에서 재생성한 결과와 다릅니다.")
    else:
        sys.stdout.buffer.write(result)


if __name__ == "__main__":
    main()
