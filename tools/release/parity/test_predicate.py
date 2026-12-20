import unittest
from pathlib import Path

import predicate_inputs as inputs
from predicate_verify import collect, compact


class PredicateParity(unittest.TestCase):
    def test_cases(self):
        rows = list(inputs.cases([dict(word="옮겨심기", tail="심기", id="NNG.csv#1")]))
        self.assertEqual([r["index"] for r in rows], list(range(6)))
        self.assertEqual([r["query"] for r in rows[::2]], ["심다", "v:심다", "adj:심다"])
        self.assertEqual(rows[0]["text"], "옮겨심기 옮겨심기를")
        self.assertEqual(rows[1]["text"], "오늘은 옮겨심기를 배웠다. 옮겨심기도 했다.")

    def test_reject_unknown_source(self):
        # 현재 테스트 파일은 감사 원본과 해시가 달라 거부되어야 한다.
        with self.assertRaisesRegex(ValueError, "audit SHA-256"):
            inputs.checked(Path(__file__), "audit")

    def test_all_ranges_and_modes(self):
        rows = collect((i, mode, [[6, 12], [19, 28]] if i in (0, 2) else [])
                       for i in range(6) for mode in (False, True))
        self.assertEqual(compact(rows, 0), "6-12,19-28;∅/6-12,19-28;∅/∅;∅")
        rows[2, True] = [[6, 12]]
        with self.assertRaisesRegex(ValueError, "모드 차이"):
            compact(rows, 0)
        with self.assertRaisesRegex(ValueError, "중복"):
            collect([(1, True, []), (1, True, [])])
