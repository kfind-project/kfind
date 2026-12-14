"""Compare the freeze with the previous downloaded excerpts and inspect label risks."""
import hashlib
import json
import re
import subprocess
from collections import Counter, defaultdict

from corpus import HERE, Leakage, WORK
from gold import documents


def prior(audit):
    for name in ("original-domains", "long-originals"):
        output = subprocess.check_output(["node", HERE.parent / "recovery" / (name + ".mjs")])
        for line in output.splitlines():
            row = json.loads(line)
            text = re.sub("[‹›]", "", row["marked"])
            if hashlib.sha256(text.encode()).hexdigest() != row["sha256"]:
                raise ValueError(row["id"])
            audit.insert([text], history=True)


def flags(doc, case):
    text = doc["text"].encode()
    for hit in case["gold"]:
        for atom in hit["atoms"]:
            a, b = atom["core"]
            end = atom["token"][1]
            noun = text[a:b].decode()
            suffix = text[b:end].decode()
            if atom["analysis"][0][1] == "noun" and suffix in ("이", "가", "은", "는", "과", "와", "을", "를"):
                if bool((ord(noun[-1]) - ord("가")) % 28) != (suffix in "이은과을"):
                    yield "allomorph"
                if suffix in ("가", "과"):
                    yield "suffix-or-particle"
            if doc["scope"] == "markdown":
                if re.match(r"(?:[*_]+|\]\([^)]+\))[가-힣]", text[end:].decode()):
                    yield "markup-boundary"
                if re.search(r"!\[[^]]*\]\([^)]*$", text[:a].decode()):
                    yield "image-metadata"


if __name__ == "__main__":
    audit = Leakage()
    prior(audit)
    print("prior", len(audit.units))
    versions = defaultdict(list)
    risks = Counter()
    with (WORK / "label-risks.jsonl").open("w") as out:
        for doc in documents():
            versions[doc["document"]].append(doc["text"])
            for case in doc["cases"]:
                reasons = sorted(set(flags(doc, case)))
                if reasons:
                    risks.update(reasons)
                    print(json.dumps([doc["document"], doc["version"], case["query_id"], reasons],
                                     ensure_ascii=False), file=out)
    for key, texts in versions.items():
        if not audit.insert(texts):
            raise ValueError(f"overlapping unit: {key}")
    print(len(versions), risks)
