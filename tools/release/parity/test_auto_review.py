import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from auto_review import cases, load, probes


class AutoReview(unittest.TestCase):
    def test_position_includes_source_and_mode(self):
        row = ["VV.csv#1", "가다", 0, 0, 6, [["가다", "Verb", "full-pos-lexicon", []]],
               "complete", "complete"]
        forced = [row[0], "v:가다", *row[2:]]
        second = ["VA.csv#2", *row[1:]]
        self.assertEqual(len(load(map(json.dumps, [row, forced, second]))), 3)
        with self.assertRaises(ValueError):
            load(map(json.dumps, [row, row]))
        for i in (-1, -2):
            incomplete = row.copy()
            incomplete[i] = "incomplete"
            with self.assertRaises(ValueError):
                load([json.dumps(incomplete)])

    def test_examples_cover_each_reviewed_source(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            probes(root)
            examples = list(map(json.loads, (root / "examples.jsonl").read_bytes().splitlines()))
        lookup = {r["index"]: r for r in examples}
        self.assertEqual(len(examples), len(lookup))
        for (source, word, tag), rival, _ in cases():
            prefix = "v:" if tag == "VV" else "adj:"
            for form in ("NFC", "NFD", "mixed"):
                for mode, q in [("auto", word), ("forced", prefix + word), ("rival", rival)]:
                    self.assertEqual(lookup[f"{source}/{mode}/{form}"]["query"], q)
            self.assertNotEqual(lookup[f"{source}/auto/NFD"]["text"],
                                lookup[f"{source}/auto/mixed"]["text"])
