import json
import tempfile
import unittest
from pathlib import Path

from word_past import forms
from word_compounds import cases as compound_cases
from word_replay import compare, inputs
from word_transitions import cases


class WordTests(unittest.TestCase):
    def test_compound_topic_does_not_consume_the_particle(self):
        import unicodedata
        heads = set()
        for _, lemma, head, tail, text, spans in compound_cases():
            if lemma not in ("여겨듣다", "건너긋다", "몰라뵈다", "찾아뵙다"):
                continue
            heads.add(head)
            if tail not in ("", "는") or head == "뵙다":
                self.assertEqual(spans, [])
                continue
            expected = {"여겨듣다": "여겨들으리라고", "건너긋다": "건너그으리라고",
                        "몰라뵈다": "몰라뵈리라고"}[lemma]
            (start, end), = spans
            self.assertEqual(start, 0)
            self.assertEqual(unicodedata.normalize("NFC", text.encode()[:end].decode()), expected)
        self.assertEqual(heads, {"듣다", "긋다", "뵈다", "뵙다"})

    def test_two_sources_share_one_raw_case_and_keep_the_correction(self):
        row = dict(lemma="뜻깊다", lexical_status="일반어", conjugations="뜯깊어|뜻깊고", pos="VA")
        source = [dict(row, source="krdict", source_id="1"),
                  dict(row, source="stdict", source_id="2")]
        result = list(forms(source))
        self.assertEqual(len(result), 4)
        self.assertEqual(result[0], ("adj:뜻깊다", "뜯깊었더라면야", ["k1", "s2"], "뜻깊었더라면야"))

    def test_boundary_probes_are_not_positive_forms(self):
        for _, _, text, kind, span, *_ in cases(True):
            if text.endswith("1."):
                self.assertEqual(kind, "경계")
            if kind == "허용" and text == "문장 학생이었는데도.":
                self.assertEqual(span, [[7, 13]])

    def test_hash_and_span_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            before, after, diff = [Path(tmp) / name for name in ("before", "after", "diff")]
            for path, spans in ((before, [[], [[0, 3]], [[3, 6]], [[0, 6]]]),
                                (after, [[[0, 3]], [], [[0, 6]], [[0, 6]]])):
                with path.open("w", encoding="utf-8") as out:
                    for i, ranges in enumerate(spans):
                        hits = [[span, path.name] for span in ranges]
                        print(json.dumps([i, False, None, None, None, False, hits, 1]), file=out)
            # 해시가 다른 입력은 혼합군 원본으로 사용할 수 없다.
            with self.assertRaisesRegex(ValueError, "해시 불일치"):
                inputs(before, "0" * 64)
            compare(before, after, diff)
            self.assertEqual([json.loads(line)[2] for line in diff.read_text().splitlines()],
                             ["추가", "소실", "교체", "근거"])
