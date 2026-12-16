import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from compound_mine import mine, read, split
from compound_sources import evidence, roots, write_table
from compound_table import render
from nikl_import import stdict_record


class CompoundTest(unittest.TestCase):
    def test_origin_and_raw_boundary(self):
        item = ET.fromstring("""<item><target_code>1</target_code><word_info>
            <word>갈아-입다01</word><origin>←갈-+-아+입-</origin>
            <pos_info><pos_code>3</pos_code><pos>동사</pos>
            <sense_info><sense_code>4</sense_code><type>일반어</type></sense_info>
            </pos_info></word_info></item>""")
        record, = stdict_record(item)
        self.assertEqual((record.source_id, record.lemma), ("1:3", "갈아입다"))
        fields = evidence(item, record)
        self.assertEqual(fields[:3], ("갈아-입다01", "01", "4"))
        self.assertEqual(fields[6], "갈+아+입")
        self.assertEqual(roots("＜옛말＞←갈-+-아+입-"), "")

    def test_homographs_are_distinct_and_the_past_must_align(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            write_table(out/"evidence.tsv", "lemma source raw roots", [
                (w, "stdict", w, "") for w in ("걸다","걷다","앉다","걸어앉다","걸어앉히다")
            ])
            write_table(out/"forms.tsv", "lemma class state surface rules", [
                ("걸다","inferred","AOrEo","걸어","ending.aoeo"),
                ("걷다","DToL","AOrEo","걸어","lexical.d-to-l"),
                ("앉다","inferred","Past","앉았","ending.past"),
                # 고의로 틀린 전체 과거형은 교집합에서 제외된다.
                ("걸어앉다","inferred","Past","걸어앉었","ending.past"),
            ])
            write_table(out/"whole-vv.tsv","lemma",[("걸어앉다",)])
            mine(out)
            rows = list(read(out/"candidates.tsv"))
            self.assertEqual([r["first"] for r in rows], ["걷다", "걸다"])
            self.assertTrue(all(r["past"] == "" and r["alternatives"] == "2" for r in rows))
            self.assertEqual(split("기어가다", set()), "family")
            self.assertEqual(split("기어가다", {"기어가다"}), "dev")

    def test_contraction_and_stem_sources(self):
        row = dict(first="돌리다", link="돌려", head="주다", alternation="Regular",
                   group="Inflect", source="stdict:1:3+Inflect:7", reason="축약")
        self.assertIn("돌려주다", render([row]))
        # 다른 초성의 축약과 기초사전 ID가 빠진 보강 행을 거절한다.
        for bad in [dict(row, link="돌켜"), dict(row, group="Supplement", link="돌리어")]:
            with self.assertRaisesRegex(ValueError, "돌리다"):
                render([bad])

    def test_generated_table_requires_unique_reviewed_rows(self):
        row = dict(first="갈다", link="갈아", head="입다", alternation="Regular",
                   group="B", source="stdict:1:3", reason="교체")
        self.assertIn("갈아입다", render([row]))
        # 중복 관계와 출처 누락은 배포 자료 생성 단계에서 거절한다.
        for rows in ([row, row], [dict(row, source="")]):
            with self.assertRaisesRegex(ValueError, "갈아"):
                render(rows)
