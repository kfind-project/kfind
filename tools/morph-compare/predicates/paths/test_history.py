import unittest
from collections import Counter

from history import BASE, active_keys, check, compare_inputs, read, resolve, reviews, unique


class HistoryTests(unittest.TestCase):
    def test_decisions(self):
        first, second, final = reviews()
        totals = Counter()
        changes = set()
        for k, row in first.items():
            label = second.get(k, row)["label"]
            if k in final:
                label = final[k]["verdict"]
                if final[k]["blind"] != label:
                    changes.add(k[0])
                    self.assertTrue(final[k]["reason"])
            totals[row["split"] == "missing", label] += 1
        self.assertEqual(changes, {"주워섬기다", "들어먹다", "까발리다", "돌려나다"})
        for missing, expected in ((False, [790, 512, 33]), (True, [86, 2, 10])):
            self.assertEqual([totals[missing, x] for x in ("성립", "불성립", "근거부족")], expected)

    def test_distinct_lemmas(self):
        self.assertEqual({k[1] for k in active_keys() if k[0] == "모아쓰다"}, {"모다", "모으다"})

    def test_invalid_records(self):
        row = next(read(BASE / "audit1335/population.tsv"))
        # 중복 키와 잘못된 후행 성분은 원장 구성 단계에서 거절한다.
        for rows in ([row, row], [dict(row, head="다")]):
            with self.assertRaisesRegex(ValueError, "중복 또는 분할 오류"):
                unique(rows)
        with self.assertRaisesRegex(ValueError, "원장 불일치"):
            check(set(), unique([row]).keys())

    def test_conflict(self):
        self.assertEqual(resolve("불성립", [{"label": "성립"}]), "충돌")
        self.assertEqual(resolve(None, []), "미연결")
        self.assertEqual(compare_inputs("불성립", {"성립"}), "충돌")
        self.assertEqual(compare_inputs("미연결", {"불성립"}), "독립입력불성립")
        self.assertEqual(compare_inputs("근거부족", {"성립"}), "근거부족")
