"""고정 감사에서 원문, 증거 범위와 대안 중 하나만 달라도 재검토한다."""

import unittest

from release_review import review, sha


class Review(unittest.TestCase):
    def setUp(self):
        text = "두 가지 방법"
        self.row = dict(text=text, hash=sha(text.encode()), before=[1, 0, 4, 10, 4, 7],
                        surface="가지", query="v:가다", oldPaths=["ending.connective-ji"], after=None,
                        method="미판정", decision="근거 부족")
        self.trace = ("analysis=4..10 constraint: ConnectiveInCountedPhrase, "
                      "analysis: 4..10, evidence: 0..10 included=false")

    def test_evidence(self):
        review(self.row, [self.trace])
        self.assertEqual(self.row["decision"], "정당한 오탐 제거")
        self.assertEqual(self.row["evidence"][0][-1], "두 가지")

    def test_unresolved_alternative(self):
        review(self.row, [self.trace, "analysis=4..10 included=true"])
        self.assertEqual(self.row["decision"], "근거 부족")

    def test_different_source(self):
        self.row["text"] = "세 가지 방법"
        with self.assertRaises(AssertionError):
            review(self.row, [self.trace])

    def test_out_of_bounds(self):
        with self.assertRaises(AssertionError):
            review(self.row, [self.trace.replace("0..10", "0..100")])


if __name__ == "__main__":
    unittest.main()
