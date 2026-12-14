import unittest

from corpus import Leakage
from freeze import atom, case, corrections
from gold import validate
from score import compare, matrix
from observe import common


class NaturalTests(unittest.TestCase):
    def test_pair_and_source_isolation(self):
        audit = Leakage()
        audit.claim("validation", ["source", "author"])
        for key in ("source", "author"):
            with self.assertRaisesRegex(ValueError, "split leak"):
                audit.claim("holdout", [key])
        text = "가나다라마바사아자차카타파하가을에는 새 책을 읽으러 도서관에 갑니다"
        self.assertTrue(audit.insert([text, "교정된 문장입니다"]))
        self.assertFalse(audit.insert(["교정된문장입니다!"]))
        self.assertFalse(audit.insert([text + "요"]))
        self.assertTrue(audit.insert(["가나다라마바사아자차카타파하"]))

    def test_utf8_and_adjustment(self):
        a = atom("산을", 0, 1, 2, "산")
        row = case("산", "lemma", [a], "목적어")
        row["query_id"] = "lemma/산"
        import hashlib
        doc = dict(text="산을", sha256=hashlib.sha256("산을".encode()).hexdigest(),
                   cases=[row], edit=None)
        validate(doc)
        a["core"][1] = 2
        with self.assertRaises(UnicodeDecodeError):
            validate(doc)
        a["core"][1] = 3
        row["adjusted"] = []
        with self.assertRaisesRegex(ValueError, "contract reason"):
            validate(doc)

    def test_partial_hit_and_incomplete(self):
        atoms = [atom("산 산", i, i+1, i+1, "산") for i in (0, 2)]
        gold = case("산", "lemma", atoms, "반복")["gold"]
        hit = dict(span=[0, 7], fragments=[[0, 3], [4, 7]], atoms=atoms)
        values, counts = compare(dict(edit=None), gold, dict(hits=[hit], limited=True), "smart")
        self.assertEqual((counts["overlap"], counts["success"], counts["incomplete"]), (1, 0, 1))
        self.assertEqual(values["span"], dict(tp=0, fp=1, fn=2, tn=0))
        self.assertEqual(values["core"]["tp"], 2)
        self.assertEqual(values["structure"]["tp"], 0)
        self.assertEqual(matrix([(0, 3)], [(0, 3)] * 2)["fp"], 1)

    def test_natural_edit_keeps_attached_particle(self):
        from collections import Counter
        kind, edit, versions = corrections("정말 좋은영화를 봤다", Counter())
        self.assertEqual(kind, "spacing")
        self.assertEqual(edit["original"], [13, 13])
        self.assertEqual(edit["corrected"], [13, 14])
        for _, text, rows in versions:
            a = rows[0]["gold"][0]["atoms"][0]
            self.assertEqual(text.encode()[slice(*a["token"])].decode(), "영화를")
        self.assertIsNone(corrections("정말 좋은 영화를 봤다", Counter()))

    def test_self_review_preserves_physical_core_and_raw(self):
        from self_review import decision
        text = "*산*을 본다"
        row = case("산", "lemma", [atom(text, 1, 2, 2, "산")], "명사")
        hits, _ = decision(dict(text=text), row, ["markup-boundary"])
        self.assertEqual(row["gold"][0]["span"], [1, 4])
        self.assertEqual(hits[0]["fragments"], [[1, 4], [5, 8]])
        self.assertEqual(hits[0]["atoms"][0]["core"], [1, 4])
        self.assertEqual(hits[0]["atoms"][0]["token"], [1, 8])
        with self.assertRaisesRegex(ValueError, "unreviewed allomorph"):
            decision(dict(text=text), row, ["allomorph"])

    def test_incomplete_exact_hit_is_only_an_observation(self):
        row = case("산", "lemma", [atom("산", 0, 1, 1, "산")], "명사")
        for status in (dict(verification="partial"), dict(enumeration="stopped"),
                       dict(limited=True)):
            values, counts = compare(dict(edit=None), row["gold"],
                                     dict(hits=row["gold"], **status), "smart")
            self.assertEqual(values["document"]["tp"], 1)
            self.assertEqual((counts["success"], counts["incomplete"]), (0, 1))

    def test_no_implicit_query_rewrite(self):
        def supported(query):
            return common(dict(scope="raw", query=query, derived=False))
        self.assertTrue(supported("걷다"))
        for query in ("v:걷다", "산 길", "산|길"):
            self.assertFalse(supported(query))
