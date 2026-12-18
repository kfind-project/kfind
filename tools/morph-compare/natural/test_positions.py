import unittest
import unicodedata
import io
import json
from unittest.mock import patch

from positions import main, occurrences


class PositionTests(unittest.TestCase):
    def test_review_only_pair_is_emitted(self):
        source = json.dumps(dict(id=1, text="내일이라면", nouns=["내일"]))
        out, err = io.StringIO(), io.StringIO()
        with patch("sys.stdin", io.StringIO(source)), patch("sys.stdout", out), patch("sys.stderr", err):
            main()
        row = json.loads(out.getvalue())
        self.assertEqual(row["positions"][0]["state"], "review")
        counts = json.loads(err.getvalue())
        self.assertEqual(counts["review_only_pairs"], 1)
        self.assertEqual(counts["extra_occurrences"], {"내일": 1})

    def test_normalized_offsets_preserve_source(self):
        for form in ("NFC", "NFD"):
            for suffix in ("까지는", "까진", "들까진", "에서부턴", "에서부터는",
                           "까지가", "에게서든지", "한테서든", "부터든지"):
                core = unicodedata.normalize(form, "학교")
                word = core + unicodedata.normalize(form, suffix)
                for token in (word, core + suffix):
                    row, = occurrences("😀 " + token)["학교"]
                    self.assertEqual(row["core"], [5, 5 + len(core.encode())])
                    self.assertEqual(row["token"], [5, 5 + len(token.encode())])
                    self.assertEqual(row["state"], "candidate")

    def test_extra_nouns_and_review_only(self):
        rows = occurrences("내일부터든지 내일이라면", ["내일"])
        self.assertEqual([p["state"] for p in rows["내일"]], ["candidate", "review"])
        self.assertEqual(occurrences("학교라고")["학교"][0]["state"], "review")
        for suffix in ("까지을", "부터이든지", "한테서이든"):
            self.assertEqual(occurrences("친구" + suffix)["친구"][0]["state"], "allomorph")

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
