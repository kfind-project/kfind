"""Score the pinned validation inventory with the same native matcher and span contract."""
import json
from collections import defaultdict

from corpus import WORK
from diversity_review import inventory, review
from observe import inputs, native
from score import Panel, compare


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
        if doc["version"] == "original":
            kind, gold = review(doc)
            source = dict(doc, edit=None) if kind == "독립 어절" else doc
            adjusted = compare(source, gold, result, name)
            contract = adjusted if row["kind"] == "compound" else values
            panels["contract/all"].add(row["query"], *contract)
            panels["self/all"].add(row["query"], *adjusted)
            panels["self/" + kind].add(row["query"], *adjusted)
    return {key: panel.report() for key, panel in sorted(panels.items())}


if __name__ == "__main__":
    docs = inventory()
    for name in ("smart", "fuzzy", "recall"):
        report = aggregate(docs, native(name, inputs(docs)), name)
        (WORK / f"diversity-{name}.json").write_text(json.dumps(report, ensure_ascii=False))
