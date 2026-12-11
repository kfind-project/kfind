"""Run fixed Korean Wikipedia revision pairs without storing their source text."""

import argparse
import hashlib
import json
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import Request, urlopen

from kolla_document_holdout import canonical
from kolla_consensus import read_consensus
from ksl_fixture import DIGESTS, source_rows
from ksl_independent_natural_errors import search


MANIFEST = Path(__file__).with_name("wikipedia-natural-errors.jsonl")
API = "https://ko.wikipedia.org/w/api.php"


def read_revisions(ids):
    params = {
        "action": "query", "prop": "revisions", "revids": "|".join(map(str, ids)),
        "rvprop": "ids|user|content", "rvslots": "main", "format": "json", "formatversion": "2",
    }
    request = Request(
        f"{API}?{urlencode(params)}",
        headers={"User-Agent": "kfind-benchmark/2.0 (https://github.com/kfind-project/kfind)"},
    )
    with urlopen(request, timeout=30) as response:
        data = json.load(response)
    return {
        revision["revid"]: (page["pageid"], revision)
        for page in data["query"]["pages"]
        for revision in page["revisions"]
    }


def validate(case, revisions):
    old, new = (revisions[case[version]] for version in ("old", "new"))
    if old[0] != case["page"] or new[0] != case["page"] or new[1]["parentid"] != case["old"]:
        raise ValueError(f"revisions are not adjacent on page {case['page']}")
    texts = []
    for version, (_, revision), target_field, span_field in (
        ("old", old, "raw", "raw_span"), ("new", new, "fixed", "corrected_span"),
    ):
        line = revision["slots"]["main"]["content"].splitlines()[case[f"{version}_line"] - 1]
        encoded = line.encode()
        start, end = case[span_field]
        if (
            hashlib.sha256(encoded).hexdigest() != case[f"{version}_sha256"]
            or encoded[start:end].decode() != case[target_field]
        ):
            raise ValueError(f"source mismatch for {case['title']} ({version})")
        texts.append(line)
    return new[1]["user"], texts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "resources", "ksl", "kolla"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    cases = [json.loads(line) for line in MANIFEST.read_text().splitlines()]
    revisions = read_revisions(case[key] for case in cases for key in ("old", "new"))
    kolla_sentences, _, _ = read_consensus(args.kolla)
    seen_texts = {canonical(text) for text in kolla_sentences}
    for split in DIGESTS:
        seen_texts.update(map(canonical, source_rows(args.ksl, split)[1].values()))
    seen_pages = set()
    seen_editors = set()
    for case in cases:
        editor, (original, corrected) = validate(case, revisions)
        key = canonical(original)
        if editor in seen_editors or case["page"] in seen_pages or key in seen_texts:
            raise ValueError(f"duplicate source in {case['title']}")
        seen_pages.add(case["page"])
        seen_editors.add(editor)
        seen_texts.add(key)
        for variant, text, query, target in (
            ("original", original, case["query"], case["raw_span"]),
            ("corrected", corrected, case["query"], case["corrected_span"]),
            ("negative", original, case["negative"], None),
        ):
            matches, status, diagnostic = search(
                args.binary, args.resources, query, text, ["--fuzzy"],
            )
            print(json.dumps({
                "page": case["page"], "query": query, "variant": variant, "gold": target,
                "matches": matches, "status": status, "diagnostic": diagnostic,
            }, ensure_ascii=False))


if __name__ == "__main__":
    main()
