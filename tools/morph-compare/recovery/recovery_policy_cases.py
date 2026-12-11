"""Build policy comparison inputs from the frozen corpora and correction revisions."""

import argparse
import csv
import hashlib
import json
import re
import subprocess
from pathlib import Path

from kolla_consensus import read_consensus
from kolla_document_holdout import fixed_cases as kolla_cases, load_groups
from ksl_independent_natural_errors import fixed_cases as ksl_cases
from ksl_fixture import source_rows
from ksl_recovery_trace import POSITIONS
from wikipedia_natural_errors import MANIFEST, read_revisions, validate


ROOT = Path(__file__).resolve().parent
POSITIONS = {**POSITIONS, "j": "particle"}


def emit(corpus, case_id, query, text, token, core=None, gold_ranges=None):
    pos, _, query = query.partition(":")
    assert query, (case_id, pos)
    print(json.dumps({
        "id": f"{corpus}/{case_id}", "query": query, "pos": POSITIONS[pos],
        "expected": token is not None, "text": text,
        "gold_byte_start": token[0] if token else None,
        "gold_byte_end": token[1] if token else None,
        "contract_core": core,
        "gold_ranges": gold_ranges,
    }, ensure_ascii=False))


def paired(corpus, case_id, query, negative, start, source, fixed, observed, corrected, scalars=0):
    for variant, text, target in (("original", source, observed), ("corrected", fixed, corrected)):
        token = [start, start + len(target.encode())]
        core = [start, start + len(target[:scalars].encode())] if scalars else None
        emit(corpus, f"{case_id}/{variant}", query, text, token, core)
    emit(corpus, f"{case_id}/negative", negative, source, None)


def git_corrections(checkout, fixture):
    for line in (ROOT / fixture).read_text().splitlines():
        case = json.loads(line)
        for variant, revision in (("before", case["commit"] + "^"), ("after", case["commit"])):
            text = subprocess.check_output(
                ["git", "-C", checkout, "show", f"{revision}:{case['file']}"], text=True,
            ).split("\n")[case["line"] - 1]
            gold = case[variant]
            assert hashlib.sha256(text.encode()).hexdigest() == gold["sha256"]
            assert text.encode()[slice(*gold["token"])].decode() == gold["word"]
            yield case, variant, text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("ksl", "fixtures", "kolla", "kolla_groups", "dubeolsik", "frontend", "toolkit", "slash"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--wikipedia", action="store_true")
    parser.add_argument("--density", type=int)
    args = parser.parse_args()
    if args.density is not None:
        assert args.density > 0
        for name, query, text, target in [
            ("frequent", "adv:다", "다 끝났다. 배에 타. 모두 기다린다.", "다"),
            ("similar-adverb", "adv:그대로", "그대로 두세요. 그래도 괜찮아요.", "그대로"),
            ("compound", "n:치즈덮밥", "치즈덮밥을 주문하고 치즈밥은 남겼다.", "치즈덮밥을"),
        ]:
            step = len(text.encode()) + 1
            gold = [[index * step, index * step + len(target.encode())]
                    for index in range(args.density)]
            emit("dense-recovery", name, query, "\n".join([text] * args.density), gold[0],
                 gold_ranges=gold)
        return

    for case, start, original, corrected in ksl_cases(args.ksl, args.fixtures, args.kolla):
        paired("ksl-202", case["sent_id"], case["query"], case["negative"], start, original,
               corrected, case["surface"], case["corrected"], int(case["core_scalars"] or 0))

    _, sentences = source_rows(args.ksl, "test")
    for count, name in [(20, "p2"), (21, "integrated")]:
        manifest = ROOT.parents[2] / "docs/benchmarks/assets" / f"natural-ksl-{name}-holdout.tsv"
        for line in manifest.read_text().splitlines()[1:]:
            case_id, observed, corrected, query, negative = line.split("\t")
            text = sentences[case_id]
            assert text.count(observed) == 1, case_id
            start = len(text[:text.index(observed)].encode())
            paired(f"ksl-{count}", case_id, query, negative, start, text,
                   text.replace(observed, corrected), observed, corrected)

    sentences, corrections, _ = read_consensus(args.kolla)
    groups = load_groups(args.kolla_groups)
    for case, start, original, corrected in kolla_cases(sentences, corrections, groups, args.ksl):
        paired("kolla-9", case["record"], case["query"], case["negative"], start, original,
               corrected, case["observed"], case["corrected"], int(case["core_scalars"]))

    for corpus, checkout, fixture in [
        ("frontend-natural", args.frontend, "frontend-fundamentals-natural-errors.jsonl"),
        ("toolkit-natural", args.toolkit, "es-toolkit-natural-errors.jsonl"),
        ("slash-natural", args.slash, "slash-natural-errors.jsonl"),
    ]:
        for case, variant, text in git_corrections(checkout, fixture):
            case_id = case["commit"]
            emit(corpus, f"{case_id}/{variant}", case["query"], text, case[variant]["token"])
            if variant == "before":
                emit(corpus, f"{case_id}/negative", case["negative"], text, None)

    if args.wikipedia:
        cases = [json.loads(line) for line in MANIFEST.read_text().splitlines()]
        revisions = read_revisions(case[key] for case in cases for key in ("old", "new"))
        for case in cases:
            _, (original, corrected) = validate(case, revisions)
            case_id = case["page"]
            emit("wikipedia-natural", f"{case_id}/before", case["query"], original, case["raw_span"])
            emit("wikipedia-natural", f"{case_id}/after", case["query"], corrected, case["corrected_span"])
            emit("wikipedia-natural", f"{case_id}/negative", case["negative"], original, None)

    seeds = set()
    for line in args.dubeolsik.read_text().splitlines():
        case = json.loads(line)
        start, end = case["gold_byte_start"], case["gold_byte_end"]
        print(json.dumps({**case, "id": f"dubeolsik/{case['id']}"}, ensure_ascii=False))
        if case["seed"] not in seeds:
            seeds.add(case["seed"])
            source = case["text"].encode()
            standard = case["standard"].encode()
            print(json.dumps({**case, "id": f"clean/{case['seed']}",
                              "text": (source[:start] + standard + source[end:]).decode(),
                              "gold_byte_end": start + len(standard)}, ensure_ascii=False))

    for index, text in enumerate(["치즈밥은 남겼다.", "치즈밥을 주문했다."]):
        emit("competition-contrast", f"cheese-{index}", "n:치즈덮밥", text, None)
    for line in (ROOT / "independent-standard-morphology.jsonl").read_text().splitlines():
        case = json.loads(line)
        text = ""
        gold = []
        for index, part in enumerate(re.split("‹([^›]+)›", case["marked"])):
            start = len(text.encode())
            text += part
            if index % 2:
                gold.append([start, len(text.encode())])
        if ":" in case["query"]:
            target = gold[0] if gold else None
            core = target if case["scope"] == "core" else None
            emit("independent-standard", case["id"], case["query"], text, target, core, gold)


if __name__ == "__main__":
    main()
