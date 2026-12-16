import unittest

from gold import candidates, inventory, splits
from score import compare


class ScopeTests(unittest.TestCase):
    def test_endings_after_consonants(self):
        mapping = inventory([dict(lemma=w, state="AOrEo", surface=s)
                             for w, s in (("알아듣다", "알아들어"), ("돌려받다", "돌려받아"),
                                          ("살아남다", "살아남아"), ("내놓다", "내놓아"))])
        for form in ("알아들으려고", "알아듣니", "알아듣는데", "돌려받으며", "살아남으려면",
                     "내놓으며", "뛰어드는데", "뛰어드니", "뛰어들면", "나가려고"):
            self.assertIn(form, mapping)
        # 받침 뒤의 매개 모음 누락과 ㄹ 탈락 누락을 검출한다.
        for form in ("알아듣면", "알아듣려고", "돌려받며", "살아남려면",
                     "내놓며", "뛰어들는데", "뛰어들니"):
            self.assertNotIn(form, mapping)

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
