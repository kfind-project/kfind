import copy
import unittest

from unicodedata import normalize

from independent import check, digest, freeze, score, example


class IndependentTests(unittest.TestCase):
    def test_public_example_split_applies_to_standalone_final_import(self):
        demo = example()
        text = "오늘은 강변을 걷는다."
        row = demo | dict(id="trial", document="other", group="river", author="writer",
                          human=True, exposure=[], split="final", variant="shore",
                          query="강변", text=text, sha256=digest(text), gold=[[10, 19]])
        check([row], [])
        # 예제를 별도 파일에 두어도 최종 평가와 그룹이 겹치면 거절한다.
        for key in ("author", "document", "group", "variant"):
            with self.assertRaisesRegex(ValueError, "split leak"):
                check([row | {key: demo[key]}], [])
        with self.assertRaisesRegex(ValueError, "split leak"):
            check([row | dict(query=normalize("NFD", demo["query"]), gold=[[20, 29]])], [])

    def test_invalid_inputs(self):
        row = example()
        for change in ({"sha256": "bad"}, {"gold": [[1, 4]]}, {"gold": [[0, 90]]}):
            with self.assertRaises(ValueError):
                check([row | change], [])
        with self.assertRaises(ValueError):
            check([row, row], [])
        with self.assertRaises(ValueError):
            check([row], [row["text"]])
        with self.assertRaisesRegex(ValueError, "split leak"):
            check([row, row | dict(id="other", split="dev", query="가다")], [])
        with self.assertRaisesRegex(ValueError, "exposed"):
            check([row | dict(split="final")], [])
        with self.assertRaisesRegex(ValueError, "near duplicate"):
            long = "가나다라마바사아자차카타파하" * 3
            import hashlib
            check([row | dict(text=long, gold=[], sha256=hashlib.sha256(long.encode()).hexdigest())],
                  [long + "끝"])

    def test_review_and_score(self):
        row = example()
        review = dict(row, reviewer="demo2", gold=row["gold"],
                      alternatives=[], reason="예시", blind=True, human=False)
        trial = dict(id=row["id"], spans=row["gold"], status="complete")
        for change in (dict(blind=False), dict(gold=[]), dict(reviewer=row["author"])):
            data = freeze([row], [review | change])
            self.assertEqual(score(data, [], 12)["pending"], 1)
            with self.assertRaises(ValueError):
                score(data, [trial], 12)
        data = freeze([row], [review])
        first = score(data, [trial], 12)
        self.assertEqual(first, score(data, [trial], 12))
        self.assertEqual(first["groups"]["example/natural"]["raw"]["span"]["tp"], 1)
        self.assertEqual(first["independent"], 0)
        changed = copy.deepcopy(data)
        changed["rows"][0]["text"] += "x"
        with self.assertRaises(ValueError):
            score(changed, [trial], 12)
