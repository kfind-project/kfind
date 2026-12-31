import unittest

from nominal_changes import classify, compare, targets


class NominalChangesTest(unittest.TestCase):
    table = [["자료보기", "phrase", "2"], ["테스트", "loan", "1"]]

    def observations(self):
        for i, (word, kind, role, a, b) in enumerate(targets(self.table)):
            for form in ("", "of-"):
                text = word + ("의" if form else "")
                end = len(text) if b == len(word) else b
                span = [3 * a, 3 * end]
                case = dict(index=i, text=text, query=word[a:b], span=span, kind=kind, role=role)
                for mode in ("replay", "derived"):
                    for precise in (False, True):
                        key = [form, mode, i, precise]
                        head = [i, precise, "complete", "complete", None, False]
                        if kind == "phrase" and role == "cross":
                            yield key, case, head + [[[[3, len(text.encode())]]], ""], head + [[], ""]
                        else:
                            yield key, case, head + [[[span]], ""], head + [[[span]], ""]

    def test_all_modes_and_ends(self):
        report = compare(self.table, reversed(list(self.observations())))
        self.assertEqual(report["targets"], 7)
        self.assertEqual(report["extended"], 4)
        self.assertEqual(report["extended-of"], 4)
        self.assertEqual(report["extended_pairs"], 2)
        self.assertEqual(report["removed"], 8)
        self.assertEqual(report["same"], 48)

    def test_missing_duplicate_and_disconnected(self):
        sample = list(self.observations())
        with self.assertRaisesRegex(ValueError, "누락 실행"):
            compare(self.table, sample[:-1])
        with self.assertRaisesRegex(ValueError, "중복"):
            compare(self.table, sample + sample[:1])
        sample[0][2][1] = True
        with self.assertRaisesRegex(ValueError, "응답 불일치"):
            compare(self.table, sample)
        sample[0][1]["text"] = "다른 어절"
        with self.assertRaisesRegex(ValueError, "입력 불일치"):
            compare(self.table, sample)

    def test_distinguish_ranges_origins_and_progress(self):
        head = [0, False, "complete", "complete", None, False]
        old = head + [[[[0, 3], ["a", "b"]]], "detail"]
        self.assertEqual(classify(old, head + [[[[0, 3], ["a"]]], "detail"]), "alternatives")
        self.assertEqual(classify(old, head + [[[[0, 6], ["a"]]], "detail"]), "ranges")
        self.assertEqual(classify(old, old[:-1] + ["other"]), "details")
        self.assertEqual(classify(old, old[:2] + ["partial"] + old[3:]), "diagnostic")
        self.assertEqual(classify(head + [[], ""], old), "added")
