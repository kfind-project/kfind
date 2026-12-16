import unittest

from gold import candidates, inventory, splits
from score import compare


class ScopeTests(unittest.TestCase):
    def test_candidates(self):
        mapping = inventory([dict(lemma=w, state="Past", surface=s)
                             for w, s in (("나가다", "나갔"), ("해결하다", "해결했"))])
        text = "긴 문장 " * 15 + "나갑고 나가습니다 해결합고 ‘나갔어요’ 해결했어요 나갑니다 나갔어요도"
        self.assertEqual([s[a:b] for _, _, s, a, b in candidates([text], mapping)],
                         ["나갔어요", "해결했어요", "나갑니다", "나갔어요"])

    def test_splits(self):
        rows = [("모아쓰다", f, "모아", "쓰다") for f in ("모다", "모으다")]
        self.assertEqual(splits(rows), splits(reversed(rows)))
        self.assertEqual(len(splits(rows)["모아쓰다"]), 2)

    def test_multiple_ranges(self):
        both = "13-16,17-26"
        self.assertEqual(compare(both, both), (2, 0, 0, 0, 0))
        self.assertEqual(compare("17-26", both, "17-26"), (1, 0, 0, 0, 1))
        self.assertEqual(compare("17-26", "13-26", "17-26"), (0, 1, 1, 0, 0))
        self.assertEqual(compare("-", "13-16", "17-26"), (0, 0, 0, 1, 1))
        # 부분 주석의 목표 밖 정답은 입력 오류다.
        with self.assertRaisesRegex(ValueError, "목표 밖"):
            compare(both, both, "17-26")
