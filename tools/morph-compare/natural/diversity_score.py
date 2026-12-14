"""Score the pinned validation inventory with the same native matcher and span contract."""
import json
from collections import defaultdict

from corpus import WORK, sha256
from observe import inputs, native
from score import Panel, compare

DIGEST = "c6754683f1f0a179d4a3053fe00973677bcac9c15e5c1e6370008c336616e16a"


def aggregate(docs, results, name):
    panels = defaultdict(Panel)
    for doc, result in zip(docs, results, strict=True):
        row, = doc["cases"]
        values = compare(doc, row["gold"], result, name)
        keys = {doc["error"], row["kind"], "all"}
        if doc["edit"]:
            keys.add("error")
        for key in keys:
            panels[doc["version"] + "/" + key].add(row["query"], *values)
    return {key: panel.report() for key, panel in sorted(panels.items())}


if __name__ == "__main__":
    path = WORK / "diversity.jsonl"
    if sha256(path) != DIGEST:
        raise ValueError("validation digest")
    docs = list(map(json.loads, path.read_text().splitlines()))
    for name in ("smart", "fuzzy", "recall"):
        report = aggregate(docs, native(name, inputs(docs)), name)
        (WORK / f"diversity-{name}.json").write_text(json.dumps(report, ensure_ascii=False))
