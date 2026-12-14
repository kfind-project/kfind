"""Validate frozen authoring rows before exposing them to adapters."""
import hashlib
import json
from collections import defaultdict

from corpus import WORK, sha256, Leakage

DIGEST = "dc0510cfa0d0fb13e55f540532e242ab02050cd86b18f5d14ed067b05ce12f1e"


def validate(doc):
    text = doc["text"].encode()
    if hashlib.sha256(text).hexdigest() != doc["sha256"]:
        raise ValueError("text digest")

    def bounds(span, empty=False):
        start, end = span
        if type(start) is not int or type(end) is not int:
            raise ValueError("non-integer coordinates")
        if not 0 <= start <= end <= len(text) or (not empty and start == end):
            raise ValueError("span bounds")
        text[:start].decode()
        text[start:end].decode()
        return start, end

    if not doc["cases"]:
        raise ValueError("empty query list")
    if doc["edit"]:
        bounds(doc["edit"][doc["version"]], True)
    ids = set()
    for row in doc["cases"]:
        if not row["query"] or row["query_id"] in ids or not row["reason"]:
            raise ValueError("query identity or reason")
        ids.add(row["query_id"])
        if row["review"] not in ("pending", "reviewed", "uncertain"):
            raise ValueError("review status")
        if row["expected"] is not bool(row["gold"]):
            raise ValueError("document label")
        if "adjusted" in row and not row.get("contract_reason"):
            raise ValueError("missing contract reason")
        for hits in [row["gold"], row.get("adjusted", [])]:
            spans = set()
            for hit in hits:
                a, b = bounds(hit["span"])
                if (a, b) in spans or not hit["atoms"]:
                    raise ValueError("duplicate or empty hit")
                spans.add((a, b))
                last = a
                for part in hit["fragments"]:
                    i, j = bounds(part)
                    if not last <= i < j <= b:
                        raise ValueError("fragment order")
                    last = j
                last = a
                for atom in hit["atoms"]:
                    i, j = bounds(atom["token"])
                    left, right = bounds(atom["core"])
                    if not last <= i <= left < right <= j <= b or not atom["analysis"]:
                        raise ValueError("atom containment")
                    last = j
                    for lemma, pos in atom["analysis"]:
                        if not isinstance(lemma, str) or not lemma or not isinstance(pos, str) or not pos:
                            raise ValueError("invalid analysis")


def documents():
    path = WORK / "gold.jsonl"
    if sha256(path) != DIGEST:
        raise ValueError("gold digest")
    audit = Leakage()
    pairs = defaultdict(dict)
    with path.open() as stream:
        for line in stream:
            doc = json.loads(line)
            validate(doc)
            key = doc["document"]
            audit.claim(doc["split"], [key.split("/")[0], key, doc.get("author"), doc.get("family")])
            versions = pairs[key]
            if doc["version"] in versions:
                raise ValueError("duplicate version")
            versions[doc["version"]] = doc
    for versions in pairs.values():
        original = versions["original"]
        edit = original["edit"]
        if edit:
            corrected = versions["corrected"]
            a, b = edit["original"]
            c, d = edit["corrected"]
            old = original["text"].encode()
            new = corrected["text"].encode()
            if (edit != corrected["edit"] or old[:a] != new[:c] or old[b:] != new[d:]
                    or old == new or [r["query_id"] for r in original["cases"]]
                    != [r["query_id"] for r in corrected["cases"]]):
                raise ValueError("correction mismatch")
        elif len(versions) != 1:
            raise ValueError("unpaired correction")
        yield from versions.values()


if __name__ == "__main__":
    print(sum(1 for doc in documents()))
