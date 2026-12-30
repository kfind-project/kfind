import json
from pathlib import Path
import tempfile
import unittest

from location_review import check, digest


class LocationReviewTest(unittest.TestCase):
    def setUp(self):
        location = dict(
            group="명사", j=1, text="한글", start=0, end=3,
            kind="extra", refs=["a", "b"],
        )
        self.location = dict(location, id=digest(location))
        self.note = dict(id=self.location["id"], status="유보", reason="분절 미확인", sources="원문")
        self.refs = [
            dict(id=k, j=1, mode=["명사", "False", "basic", 0], unit=unit,
                 span=[0, 3], kind="extra")
            for k, unit in [("a", "full"), ("b", "core")]
        ]

    def test_distinct_units(self):
        result = check([self.location], self.refs, [self.note])
        self.assertEqual((result["locations"], result["references"]), (1, 2))
        self.assertEqual(result["groups"]["명사"]["유보"], 1)

    def test_invalid_ledgers(self):
        for reason, location, refs, notes in [
            ("중복 ID", self.location, self.refs, [self.note, dict(self.note, status="성분")]),
            ("미판독", self.location, self.refs, []),
            ("근거 누락", self.location, self.refs, [dict(self.note, reason=" ")]),
            ("잘못된 참조", self.location, self.refs[:1], [self.note]),
            ("불일치", self.location, [self.refs[0], dict(self.refs[1], j=2)], [self.note]),
            ("위치 해시", dict(self.location, text="한자"), self.refs, [self.note]),
            ("남은 참조", self.location, self.refs + [dict(self.refs[0], id="c")], [self.note]),
        ]:
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                check([location], refs, notes)

    def test_source_reply(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            rel = Path("명사/False/basic/input/result.jsonl")
            path = root / rel
            path.parent.mkdir(parents=True)
            source = dict(text="한글", query="한", gold=[])
            answer = ["complete", "complete", None, False, [[[0, 3], "한"]], "상세"]
            path.write_text(json.dumps([1, source, [answer, answer]]), encoding="utf-8")
            mode = self.refs[0]["mode"]
            hits = [[[0, 3, 0, 3], answer[4][0]]]
            key = digest(["한글", "한", mode, "full", "extra", 0, 3, hits, answer, []])
            ref = dict(self.refs[0], id=key, path=str(rel), hits=hits, answer=digest(answer))
            loc = dict(self.location, query="한", expected=[], refs=[key])
            del loc["id"]
            loc["id"] = digest(loc)
            note = dict(self.note, id=loc["id"])
            self.assertEqual(check([loc], [ref], [note], root)["references"], 1)
            # 원본 대안이 달라지면 같은 위치라도 기존 판독을 재사용할 수 없다.
            answer[5] = "다른 상세"
            path.write_text(json.dumps([1, source, [answer, answer]]), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "상세 응답 불일치"):
                check([loc], [ref], [note], root)
