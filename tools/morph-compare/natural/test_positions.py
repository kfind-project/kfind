import unittest

from positions import occurrences


class PositionTests(unittest.TestCase):
    def test_internal_occurrences_require_review(self):
        for noun, text in [("음악", "음악가가 음악을 연주한다."),
                           ("한국", "한국인이 한국을 소개한다.")]:
            rows = occurrences(text)[noun]
            self.assertEqual([row["state"] for row in rows], ["review", "candidate"])
            self.assertEqual(rows[1]["core"], [13, 19])
            self.assertEqual(rows[1]["token"], [13, 22])

    def test_every_position_and_query(self):
        text = "학교에서든지 역사까지를 학교서든 학교에서 학교엔"
        rows = occurrences(text)
        self.assertEqual([r["token"] for r in rows["학교"]],
                         [[0, 18], [35, 47], [48, 60], [61, 70]])
        self.assertEqual(rows["역사"][0]["token"], [19, 34])
        for noun in ("학교", "역사"):
            self.assertTrue(all(r["state"] == "candidate" for r in rows[noun]))

    def test_bad_allomorph_is_not_negative_gold(self):
        for text in ("학교이", "학교까지을", "학교까지이", "학교만큼나", "학교이든지"):
            self.assertEqual(occurrences(text)["학교"][0]["state"], "allomorph")
        for text in ("한국이든지", "학교든지", "학교만큼이나", "학생들까지가"):
            self.assertEqual(occurrences(text)[text[:2]][0]["state"], "candidate")
