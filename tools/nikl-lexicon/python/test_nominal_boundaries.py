from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from nominal_boundaries import Catalog  # noqa: E402


class NominalBoundaryTest(unittest.TestCase):
    def setUp(self):
        self.data = Catalog()

    def noun(self, word, origin, category="한자어"):
        self.data.record("stdict", "1", word, {"명사"}, "단어", category, origin)

    def test_spacing_alone_does_not_supply_a_decomposition(self):
        for source in ("stdict", "opendict"):
            self.data.record(source, "2", "학교^생활", set(), "구", "한자어", "學校生活")
        self.assertIsNone(self.data.phrase("학교생활"))
        self.noun("학교", "學校")
        self.noun("생활", "生活")
        self.assertIsNone(self.data.phrase("학교생활"))
        self.data.examples["학교생활", ("학교", "생활")] = "3"
        self.assertEqual(self.data.phrase("학교생활")[0], [0, 2, 4])
        self.noun("학교생-활", "學校生活")
        self.assertIsNone(self.data.phrase("학교생활"))

    def test_loan_requires_an_incompatible_origin_and_unanchored_name(self):
        for source in ("stdict", "opendict"):
            self.data.record(source, "1", "가스펠", {"명사"}, "단어", "외래어", "gospel")
        self.noun("가스", "gas", "외래어")
        origin, _ = self.data.loan("가스펠")
        nodes = {(0, 2): {"NNG"}, (2, 3): {"NNP"}}
        self.assertEqual(list(self.data.cuts("가스펠", origin, nodes)), [(2, "가스", "펠")])
        self.assertFalse(list(self.data.cuts("가스펠", "gasx", nodes)))
        self.assertFalse(list(self.data.cuts("가스펠", "xgasy", nodes)))
        self.data.constituents.add("펠")
        self.assertFalse(list(self.data.cuts("가스펠", origin, nodes)))
        self.data.constituents.clear()
        nodes[2, 3].add("NNG")
        self.assertFalse(list(self.data.cuts("가스펠", origin, nodes)))
        nodes[2, 3].remove("NNG")
        self.noun("펠", "fell", "외래어")
        self.assertFalse(list(self.data.cuts("가스펠", origin, nodes)))

    def test_origin_composition_is_protected(self):
        for source in ("stdict", "opendict"):
            self.data.record(source, "1", "북카페", {"명사"}, "단어", "외래어", "bookcafe")
        self.noun("북", "book", "외래어")
        self.noun("카페", "cafe", "외래어")
        self.assertIsNone(self.data.loan("북카페"))
