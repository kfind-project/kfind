"""고정 UD 주석과 NIKL 진단 기록으로 Embedded 용언 검토표를 만든다."""
import argparse
import csv
import hashlib
import json
import re
import subprocess
import sys
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

SOURCES = {
    "kaist-ud-dev": "a1ce2dceee65683c2df3b0cce96c83d01e5ff67756060b998fe01d8bc8ca4faa",
    "ksl-ud-train": "80659ebe423e6b39fdcd4a5eed3251de5f78b3ddede837f69cf98934e1f5c8bd",
}
FIELDS = """lemma fine_pos source_record_ids source_versions license_scope source_groups
document_frequency eligible_inflected_documents embedded_missed_documents missed_forms
existing_analysis competing_analyses alternation flags evidence decision reason score""".split()


def collect(keys):
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "recovery"))
    from ksl_fixture import pilot_document_id
    documents = defaultdict(set)
    forms = defaultdict(set)
    for group, digest in SOURCES.items():
        raw = Path(f"target/corpora/ko_{group}.conllu").read_bytes()
        if hashlib.sha256(raw).hexdigest() != digest:
            raise ValueError(group)
        for line in raw.decode().splitlines():
            if line.startswith("# sent_id = "):
                sid = line.split()[-1]
                doc = sid.split("-s")[0] if group.startswith("kaist") else pilot_document_id(sid)
                documents[group].add(doc)
            elif line and line[0].isdigit():
                _, word, lemma, _, tags, _, _, _, features, _ = line.split("\t")
                tag = tags.split("+")[0]
                key = lemma.split("+")[0] + "다", {"paa": "VA", "pvg": "VV"}.get(tag, tag)
                if key in keys and "Typo=Yes" not in features:
                    documents[key, group].add(doc)
                    if (re.fullmatch(r"(?:paa|pvg|VA|VV)(?:\+[eE]\w+)+", tags)
                            and word.startswith(key[0][0]) and diagnostic(key[0], key[1], word[1:])):
                        forms[key, group].add((doc, word))
    return documents, forms


def diagnostic(lemma, pos, suffix):
    """받침 있는 규칙 어간에서 직접 확인할 수 있는 활용만 센다."""
    if suffix in ("고", "게", "을", "으면", "지만", "습니다", "지"):
        return True
    if suffix == "는":
        return pos == "VV" or lemma.endswith(("있다", "없다"))
    if suffix == "은":
        return not lemma.endswith(("있다", "없다"))
    bright = (ord(lemma[0]) - ord("가")) // 28 % 21 in (0, 8)
    return suffix in (("아", "아서", "았다", "아야") if bright else ("어", "어서", "었다", "어야"))


def plan(binary, lemma, embedded):
    args = ["--embedded"] if embedded else []
    run = subprocess.run([binary, *args, "--explain", "query", "--", lemma],
                         text=True, capture_output=True)
    labels = re.findall(r"fine_pos: (\S+)", run.stdout)
    if run.returncode not in (0, 1) or not labels:
        raise ValueError((lemma, run.stderr, run.stdout))
    return "|".join(sorted(set(labels)))


def inventory(binary):
    keys = defaultdict(list)
    with open("data/enriched/REPORT.tsv") as source:
        for r in csv.DictReader(source, delimiter="\t"):
            if (len(r["lemma"]) == 2 and r["krdict_ids"] and r["stdict_ids"]
                    and (r["status"] in ("regular-control", "core-duplicate", "mixed-regular")
                         or r["surface"] == r["lemma"][0] + "는")):
                keys[r["lemma"], r["pos"]].append(r)
    documents, forms = collect(keys)
    rows = []
    for key, records in keys.items():
        lemma, pos = key
        existing = plan(binary, lemma, True)
        competing = plan(binary, lemma, False)
        counts = [len({doc for doc, _ in forms[key, g]}) for g in SOURCES]
        missed = counts if existing == "literal" else [0, 0]
        words = sorted({word for g in SOURCES for _, word in forms[key, g] if existing == "literal"})
        denominators = [len(documents[g]) for g in SOURCES]
        score = sum(Fraction(n, d) for n, d in zip(missed, denominators)) / len(SOURCES)
        status = "|".join(sorted({r["status"] for r in records}))
        if existing != "literal":
            reason = "기존 분석"
        elif "mixed-regular" in status or any(k != key and k[0] == lemma for k in keys):
            reason = "품사·활용 중의"
        elif not all(missed):
            reason = "두 출처 활용 근거 부족"
        elif "general-adverb" in competing or ("auxiliary-verb" in competing and pos == "VV"):
            reason = "부사·보조 용언 경쟁"
        elif status != "dictionary-conjugation" and "|" in competing:
            reason = "복수 품사·진단형 미확정"
        else:
            reason = "양쪽 활용과 사전 진단"
        ids = sorted({r["krdict_ids"] + "/" + r["stdict_ids"] for r in records})
        alternations = sorted({r["alternation"] for r in records})
        flags = sorted({r["flags"] for r in records})
        eligible = reason == "양쪽 활용과 사전 진단"
        if eligible and status == "dictionary-conjugation":
            flags = ["NEUN_ADNOMINAL_ONLY"]
            alternations = ["Regular"]
        row = [lemma, pos, ";".join(ids),
               "KR20260619/STD20260705/UD2.18", "CC-BY-SA-KR2.0/UD4.0",
               "Kaist/KSL", [len(documents[key, g]) for g in SOURCES], counts,
               missed, "|".join(words), existing, competing, "|".join(alternations),
               "|".join(flags), status, "검토" if eligible else "보류", reason, score]
        rows.append(((-score, -sum(bool(n) for n in missed), -len(words), key), row))
    print("분모", denominators, file=sys.stderr)
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(FIELDS)
    writer.writerows(row for _, row in sorted(rows))


def validation(runner, group):
    """선정 표 고정 후 각 문장의 단일 어간과 부재 어간을 함께 검색한다."""
    digest = {**SOURCES, "gsd-ud-train": "0bd96ceae934d1089ece599b8904b43b0074df75e41a8e07e4b72264337b39f8"}
    raw = Path(f"target/corpora/ko_{group}.conllu").read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest[group]:
        raise ValueError(group)
    with open("docs/benchmarks/assets/embedded-predicates/selection.tsv") as table:
        keys = {r["lemma"]: r["fine_pos"] for r in csv.DictReader(table, delimiter="\t")
                if r["decision"] == "검토"}
    seen = set()
    requests, gold = [], []
    for line in raw.decode().splitlines():
        if line.startswith("# sent_id = "):
            sid = line.split()[-1]
        elif line.startswith("# text = "):
            text = line[9:]
        elif line and line[0].isdigit():
            _, word, lemma, _, tags, _, _, _, features, _ = line.split("\t")
            key = lemma.split("+")[0] + "다"
            tag = tags.split("+")[0]
            if (key not in keys or "Typo=Yes" in features
                    or {"paa": "VA", "pvg": "VV"}.get(tag, tag) != keys[key]
                    or not re.fullmatch(r"(?:paa|pvg|VA|VV)(?:\+[eE]\w+)+", tags)
                    or not word.startswith(key[0]) or not diagnostic(key, keys[key], word[1:])
                    or text.count(key[0]) != 1 or word not in text or text in seen):
                continue
            seen.add(text)
            start = len(text.split(word)[0].encode())
            negative = next(q for q in keys if q[0] not in text)
            for query, expected in [(key, [[start, start + len(word.encode())]]), (negative, [])]:
                requests.append(dict(text=text, query=query, derived=False, scope="raw"))
                gold.append(dict(id=sid, query=query, expected=expected))
    payload = "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in requests)
    output = subprocess.check_output([runner, "smart", "E"], input=payload.encode())
    for case, result in zip(gold, output.splitlines(), strict=True):
        print(json.dumps(dict(**case, result=json.loads(result)), ensure_ascii=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", help="선정용 기준 CLI 또는 검증용 natural-search 경로")
    parser.add_argument("--validate", choices=[*SOURCES, "gsd-ud-train"])
    args = parser.parse_args()
    if args.validate:
        validation(args.binary, args.validate)
    else:
        inventory(args.binary)
