import unittest

from connected_reviews import assess_reading, regular_form


class IndependentForms(unittest.TestCase):
    def test_regular_boundaries(self):
        for stem, expected in [("가", "간"), ("먹", "먹은"), ("살", "산")]:
            self.assertEqual(regular_form(stem, "ending.past-adnominal"), expected)
        self.assertEqual(regular_form("티", "ending.nominalizer"), "팀")
        self.assertEqual(regular_form("델", "ending.present-adnominal"), "데는")
        self.assertEqual(regular_form("딸", "ending.future-adnominal"), "딸")
        self.assertIsNone(regular_form("살", "ending.nominalizer"))

    def test_standalone_evidence(self):
        paths = [["티다", "Verb", "forced", ["ending.nominalizer"]]]
        entry = "O401368=VV/옛말"
        for left, core, right, ref, label in [
            ("", "팀", "", entry, "정상 본품사"),
            ("", "팀", "", "-", "근거 부족"),
            ("", "팀", "은", entry, "근거 부족"),
            ("한", "팀", "", entry, "근거 부족"),
            ("", "틴", "", entry, "근거 부족"),
        ]:
            self.assertEqual(assess_reading(left, core, right, paths, ref, "중첩/팀")[0], label)
        with self.assertRaises(ValueError):
            assess_reading("", "팀", "", paths, entry, "중첩/")
