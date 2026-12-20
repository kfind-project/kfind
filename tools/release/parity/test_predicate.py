import unittest
from pathlib import Path

import predicate_inputs as inputs
from predicate_verify import collect, compact
from residual import positions, query_modes
from residual_history import reviews


class PredicateParity(unittest.TestCase):
    def test_review_requires_an_observed_position_and_reason(self):
        key = ("VV.csv#1", 0, 3, 9)
        row = dict(원천=key[0], 문서="0", 시작="3", 끝="9", 자동="허용 동형", 근거="독립 인명")
        self.assertEqual(reviews([row], {key})[key], ("허용 동형", "독립 인명"))
        # 근거 누락, 사라진 위치, 범위 변경, 중복 처분을 각각 거절해야 한다.
        for rows, observed in [([dict(row, 근거=" ")], {key}), ([row], set()),
                               ([dict(row, 끝="6")], {key}), ([row, row], {key})]:
            with self.assertRaisesRegex(ValueError, "중복, 미관측 또는 근거 누락"):
                reviews(rows, observed)

    def test_residual_counts_positions_per_source_and_document(self):
        ok = ("SearchProgress { enumeration: Complete, verification: Complete, "
              "precision_profile: None, presentation_limited: false }")
        rows = [
            ("VV.csv#1", "읽다", 3, [[0, 6], [0, 6], [7, 13]], ok),
            ("VV.csv#1", "v:읽다", 3, [[0, 6]], ok),
            ("VV.csv#2", "읽다", 3, [[0, 6]], ok),
            ("VV.csv#1", "v:읽다", 4, [[0, 6]], ok),
        ]
        modes = query_modes([("VV.csv#1", "읽다", "VV"), ("VV.csv#2", "읽다", "VV")])
        auto, tagged = positions(rows, modes)
        self.assertEqual(auto & tagged, {("VV.csv#1", 3, 0, 6)})
        self.assertEqual((len(auto - tagged), len(tagged - auto)), (2, 1))
        # 한도 초과를 무적중으로 집계하면 안 된다.
        with self.assertRaisesRegex(ValueError, "VerificationLimit"):
            positions([("VV.csv#1", "읽다", 3, [], "VerificationLimit")], modes)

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
