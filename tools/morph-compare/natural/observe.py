"""Feed only query and source to each search implementation."""
import json
import subprocess
import sys

from corpus import HERE, WORK
from gold import DIGEST, documents

sys.path.insert(0, str(HERE.parent / "workflows"))
from run import wire_payload
from external_workers import lindera_batch
from python_worker import load_analyzer

NATIVE = ("smart", "exact", "broad", "precise", "fuzzy", "recall")
EXTERNAL = ("kiwi", "mecab-ko", "lindera", "nori")
LINDERA = HERE.parent / "external/lindera-runner/target/release/lindera-benchmark-runner"


def inputs(docs):
    for index, doc in enumerate(docs):
        for case in doc["cases"]:
            yield dict(document=index, text=doc["text"], scope=doc["scope"],
                       query=case["query"], derived=case["derived"])


def native(name, requests):
    binary = HERE.parent / "runner/target/release/natural-search"
    payload = "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in requests)
    output = subprocess.check_output([binary, name], input=payload.encode())
    return [json.loads(line) for line in output.splitlines()]


def external(name, texts, requests):
    if name == "nori":
        workload = dict(documents=[dict(text=t) for t in texts], queries=requests,
                        schedule=list(range(len(requests))))
        result = json.loads(subprocess.check_output(
            ["java", "-XX:ActiveProcessorCount=1", "-cp",
             str(WORK / "benchmark/nori") + ":" + str(WORK / "benchmark/nori/*"), "NoriSearch"],
            input=wire_payload(workload, True)))
        for i, sample in enumerate(result["samples"]):
            if sample["query"] != i or any(d != requests[i]["document"] for d, _, _ in sample["hits"]):
                raise ValueError("Nori alignment")
            yield dict(hits=[dict(span=[a, b]) for _, a, b in sample["hits"]])
        return

    if name == "lindera":
        tokens, metadata = lindera_batch(texts, LINDERA, {})
    else:
        tokenize, convert, metadata = load_analyzer(name)
        tokens = [convert(t, parsed) for t, parsed in tokenize(texts)]
    print(name, metadata, flush=True)
    for request in requests:
        found = {}
        for token in tokens[request["document"]]:
            if token.lemma == request["query"]:
                span = token.byte_start, token.byte_end
                found.setdefault(span, set()).add((token.lemma, token.pos))
        yield dict(hits=[dict(span=list(span), analysis=sorted(values))
                         for span, values in sorted(found.items())])


def common(row):
    return (row["scope"] == "raw" and not row["derived"]
            and not any(c in row["query"] for c in ":|() "))


def run(name, docs, requests):
    if name in NATIVE:
        return native(name, requests)
    supported = [row for row in requests if common(row)]
    output = iter(external(name, [d["text"] for d in docs], supported))
    mapped = [next(output) if common(row) else None for row in requests]
    if next(output, None) is not None:
        raise ValueError("extra response")
    return mapped


if __name__ == "__main__":
    docs = list(documents())
    requests = list(inputs(docs))
    for name in sys.argv[1:] or NATIVE + EXTERNAL:
        if name not in NATIVE + EXTERNAL:
            raise ValueError(name)
        rows = run(name, docs, requests)
        if len(rows) != len(requests):
            raise ValueError("missing response")
        with (WORK / f"natural-{name}.jsonl").open("w") as out:
            for index, row in enumerate(rows):
                print(json.dumps([DIGEST, name, index, row], ensure_ascii=False), file=out)
        print(name, len(rows), flush=True)
