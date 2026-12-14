"""Paired search evaluation, including incomplete and unsupported observations."""
import json
import statistics
from collections import Counter, defaultdict

from observe import WORK, NATIVE, EXTERNAL, common, documents, inputs
from analysis import detection_metrics, span_counts
from gold import DIGEST


def matrix(gold, actual):
    tp = (Counter(gold) & Counter(actual)).total()
    return Counter(tp=tp, fp=len(actual)-tp, fn=len(gold)-tp,
                   tn=int(not gold and not actual))


def ratio(a, b):
    return a / b if b else None


def compare(doc, gold, result, name):
    hits = result["hits"]
    partial = (result.get("verification", "complete") != "complete"
               or result.get("enumeration", "complete") != "complete" or result.get("limited", False))
    expected = [tuple(h["span"]) for h in gold]
    observed = [tuple(h["span"]) for h in hits]
    spans = matrix(expected, observed)
    values = dict(document=matrix([1] if gold else [], [1] if hits else []), span=spans)
    metrics = Counter(pairs=1, incomplete=int(partial), positives=len(expected),
                      success=int(not partial and not spans["fp"] and not spans["fn"]),
                      overlap=span_counts(expected, observed, True)["tp"])
    if doc["edit"] and doc["version"] == "original" and gold:
        metrics["errors"] = len(expected)
        metrics["retrieved"] = spans["tp"]
        if name in NATIVE:
            recovered = [tuple(h["span"]) for h in hits if h["recovered"]]
            values["recovery"] = matrix(expected, recovered)
            edits = {tuple(e) for h in hits for e in h["edits"]}
            values["edit"] = matrix([tuple(doc["edit"]["original"])], edits)
    atoms = [a for h in gold for a in h["atoms"]]
    if name in NATIVE:
        found = [a for h in hits for a in h["atoms"]]
        for field in ("core", "token"):
            values[field] = matrix([tuple(a[field]) for a in atoms],
                                   [tuple(a[field]) for a in found])
        def fragments(rows):
            return [tuple(map(tuple, h["fragments"] or [h["span"]])) for h in rows]
        values["structure"] = matrix(fragments(gold), fragments(hits))
    if name != "nori":
        analyses = [(a["core"], a["analysis"]) for a in found] if name in NATIVE else [
            (h["span"], h["analysis"]) for h in hits]
        valid = sum(any(core == a["core"] and any(p in a["analysis"] for p in options)
                        for core, options in analyses) for a in atoms)
        metrics.update(analysis_hits=valid, analysis_targets=len(atoms))
    return values, metrics


class Panel:
    def __init__(self):
        self.matrices = defaultdict(Counter)
        self.counts = Counter()
        self.by_query = defaultdict(Counter)

    def add(self, query, values, metrics):
        for field, counts in values.items():
            self.matrices[field].update(counts)
        self.counts.update(metrics)
        self.by_query[query].update(values["document"])

    def report(self):
        c = self.counts
        matrices = {field: detection_metrics(row) for field, row in self.matrices.items()}
        queries = [detection_metrics(row) for row in self.by_query.values()]
        macro = {}
        for field in ("precision", "recall", "f1"):
            defined = [q[field] for q in queries if q[field] is not None]
            macro[field] = dict(n=len(defined), mean=statistics.mean(defined) if defined else None)
        return dict(counts=c, micro=matrices, macro=macro,
                    exact=ratio(self.matrices["span"]["tp"], c["positives"]),
                    overlap=ratio(c["overlap"], c["positives"]),
                    success=ratio(c["success"], c["pairs"]),
                    error_retrieval=ratio(c["retrieved"], c["errors"]),
                    analysis=ratio(c["analysis_hits"], c["analysis_targets"]))


def groups(doc, case, request):
    yield "all"
    for key in ("genre", "version", "split", "error", "scope"):
        yield key + "/" + doc[key]
    yield "kind/" + case["kind"]
    if doc["edit"]:
        yield doc["error"] + "/" + doc["version"]
    if common(request):
        yield "common"
        if doc["split"] == "holdout":
            yield "common/holdout"
    if doc["split"] == "holdout" and case["kind"] in ("lemma", "control"):
        yield "untagged/holdout"


def evaluate(name, docs, requests):
    panels = defaultdict(Panel)
    reviews = []
    paired = {}
    source = WORK / f"natural-{name}.jsonl"
    cases = ((doc, row) for doc in docs for row in doc["cases"])
    reviewed = any("adjusted" in row for doc in docs for row in doc["cases"])
    with source.open() as stream:
        for i, ((doc, row), request, line) in enumerate(zip(cases, requests, stream, strict=True)):
            digest, backend, index, obs = json.loads(line)
            if (digest, backend, index) != (DIGEST, name, i):
                raise ValueError("misaligned observation")
            if (obs is None) != (name in EXTERNAL and not common(request)):
                raise ValueError("unsupported request mismatch")
            labels = list(groups(doc, row, request))
            if obs is None or row["review"] == "uncertain":
                for label in labels:
                    key = "unsupported" if obs is None else "uncertain"
                    panels[label].counts[key] += 1
                    if label == "all" or reviewed:
                        panels["adjusted/" + label].counts[key] += 1
                continue
            raw = compare(doc, row["gold"], obs, name)
            adjusted = raw
            if "adjusted" in row:
                reviews.append([doc["document"], doc["version"], row["query_id"], row["contract_reason"]])
                adjusted = compare(doc, row["adjusted"], obs, name)
            for label in labels:
                panels[label].add(row["query_id"], *raw)
                if label == "all" or reviewed:
                    panels["adjusted/" + label].add(row["query_id"], *adjusted)
            if "common/holdout" in labels:
                paired.setdefault(doc["document"], []).append(raw[1]["success"])
    return dict(reviews=reviews, panels={k: v.report() for k, v in panels.items()}), paired


def bootstrap(smart, other):
    import numpy as np

    if smart.keys() != other.keys():
        raise ValueError("different document sets")
    delta = [statistics.mean(other[k]) - statistics.mean(smart[k]) for k in smart]
    rng = np.random.default_rng(220)
    means = [rng.choice(delta, size=(100, len(delta))).mean(axis=1) for _ in range(20)]
    return [statistics.mean(delta), *np.quantile(np.concatenate(means), [.025, .975]).tolist()]


def inventory(docs):
    rows = [r for d in docs for r in d["cases"]]
    return dict(units=len(set(d["document"] for d in docs)), versions=len(docs),
                queries=len(set(r["query"] for r in rows)), pairs=len(rows),
                positive=sum(r["expected"] for r in rows), negative=sum(not r["expected"] for r in rows),
                spans=sum(len(r["gold"]) for r in rows),
                multi=sum(len(r["gold"]) > 1 for r in rows),
                review=Counter(r["review"] for r in rows))


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-review", action="store_true")
    args = parser.parse_args()
    if args.self_review:
        from self_review import reviewed
        with (WORK / "natural-self-review.jsonl").open("w") as sheet:
            docs = list(reviewed(documents(), sheet))
        output = "natural-self-report.json"
    else:
        docs = list(documents())
        output = "natural-report.json"
    requests = list(inputs(docs))
    reports = {}
    for name in NATIVE + EXTERNAL:
        result, paired = evaluate(name, docs, requests)
        if name == "smart":
            reference = paired
        result["success_delta_vs_smart"] = bootstrap(reference, paired)
        reports[name] = result
        print(name, result["panels"]["all"]["counts"], flush=True)
    totals = {"all": inventory(docs)}
    for field in ("genre", "split", "version", "error"):
        for key in sorted({d[field] for d in docs}):
            totals[field + "/" + key] = inventory([d for d in docs if d[field] == key])
    (WORK / output).write_text(json.dumps(dict(totals=totals, reports=reports,
        gold_digest=DIGEST, layer="self" if args.self_review else "raw")))
