import unittest

from residual import query_modes
from residual_review import boundaries, decisions, signature


class RouteReview(unittest.TestCase):
    def setUp(self):
        self.auto = ("VV.csv#1", 0, 0, 6, "auto")
        self.forced = (*self.auto[:-1], "forced")
        self.old = {self.auto: [["간다", "ProperNoun", "full-pos-lexicon", []]],
                    self.forced: [["간다", "Verb", "forced", ["ending.final-da"]]]}

    def row(self, key, after):
        return dict(원천=key[0], 문서="0", 시작="0", 끝="6", 방식=key[-1],
                    판정="허용 동형" if key == self.auto else "근거 부족",
                    원형="사전 원형 확인" if key == self.auto else "미확인",
                    근거="독립 지명" if key == self.auto else "동사 원형 미확인",
                    경계="독립", 출처="NNP" if key == self.auto else "forced",
                    이전=signature(self.old.get(key)), 현재=signature(after.get(key)))

    def test_modes_are_independent(self):
        self.assertEqual(query_modes([("s", "v:가다", "VV")])["s", "v:가다"], "auto")
        for keys in [[self.auto], [self.forced], [self.auto, self.forced]]:
            data = {key: self.old[key] for key in keys}
            result = decisions([self.row(k, data) for k in keys], data, data)
            self.assertEqual([result[k]["판정"] for k in keys],
                             ["허용 동형" if k == self.auto else "근거 부족" for k in keys])
            self.assertEqual(decisions([], data, data), {})

    def test_add_remove_and_path_only(self):
        added = (*self.auto[:3], 9, "auto")
        after = {added: self.old[self.auto], self.forced: self.old[self.forced] * 2}
        rows = []
        for key in (added, self.auto, self.forced):
            row = self.row(key, after)
            row.update(끝=str(key[3]), **{"변경 근거": "조사 결합 경계와 추가 경로 확인"})
            rows.append(row)
        self.assertEqual(len(decisions(rows, self.old, after)), 3)
        # 세 종류의 차이를 각각 누락하거나 경로를 바꾸면 거부한다.
        for row in rows:
            with self.assertRaisesRegex(ValueError, "미승인"):
                decisions([r for r in rows if r != row], self.old, after)
        with self.assertRaisesRegex(ValueError, "출처"):
            decisions([dict(rows[0], 현재="-")], self.old, after)
        with self.assertRaisesRegex(ValueError, "변경 근거"):
            decisions([dict(rows[0], **{"변경 근거": " "})], self.old, after)

    def test_invalid_evidence_and_offsets(self):
        row = self.row(self.auto, self.old)
        for rows in [[row, row], [dict(row, 방식="unknown")], [dict(row, 근거=" ")]]:
            with self.assertRaisesRegex(ValueError, "중복|미관측|누락"):
                decisions(rows, self.old, self.old)
        docs = [dict(index=0, text="간다는")]
        self.assertEqual(boundaries(docs, self.auto), ("", "간다", "는"))
        for i, a, b in [(-1, 0, 6), (0, -1, 6), (0, 1, 6), (0, 0, 10), (0, 6, 6)]:
            with self.assertRaises(ValueError):
                boundaries(docs, ("s", i, a, b, "auto"))
