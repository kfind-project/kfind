import unittest

from reserve import proposals


class ProposalTests(unittest.TestCase):
    def test_candidate_families(self):
        self.assertIn(("v:읽다", [[5, 14]], "verb"), list(proposals("😀 읽자니", 1)))
        self.assertIn(("n:학교", [[0, 12]], "chain"), list(proposals("학교까진", 1)))
        self.assertIn(("v:가다", [], "contrast"), list(proposals("숙소가 좋다", 1)))
        self.assertNotIn("v:보다", [q for q, _, _ in proposals("보는다", 1)])
