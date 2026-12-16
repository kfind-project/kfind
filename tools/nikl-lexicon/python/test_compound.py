import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from compound_mine import mine, read, split
from compound_review import classify, matrix
from compound_sources import evidence, roots, write_table
from compound_table import render
from compound_policy import predict
from compound_ledger import unique
from compound_release import changes, entry
from nikl_import import stdict_record


class CompoundTest(unittest.TestCase):
    def test_dictionary_pair_requires_two_sources(self):
        row = dict(group="Pair", first="열다", link="열어", head="젖트리다",
                   source="stdict:234889:234889001+stdict:478264", reason="병행 표기",
                   evidence="열어젖트리다,열어젖트려", alternation="Regular")
        self.assertIn("Compound::pair(", render([row]))
        with self.assertRaises(ValueError):
            render([dict(row, source="stdict:234889:234889001")])

    def test_scoped_relation(self):
        row = dict(first="날다",link="날아",head="돌다",group="Scoped",reason="동작 연결",
                   alternation="Regular",source="stdict:60290:60290001",evidence="날아돌다")
        self.assertIn('Compound::supplement("날다", "날아", "날아돌다"',render([row]))
        # 다른 전체어의 근거나 일반 경로와 겹치는 키를 거절한다.
        for invalid in [[dict(row,evidence="날아예다")],[row,dict(row,group="Reviewed")]]:
            with self.assertRaisesRegex(ValueError,"날아"):
                render(invalid)

    def test_compound_inherits_ha_inflection(self):
        row = dict(whole="둘러말하다",first="두르다",link="둘러",head="말하다",
                   classes="inferred",split="dev",rationale="활용 대조",
                   source_ids="stdict:1:2",form_evidence="둘러말하다,둘러말해")
        self.assertIn("LexicalAlternation::Ha",render([entry(row)]))
        # 활용 유형을 일반형으로 바꾸거나 원천의 전체어를 잃은 행은 거절한다.
        for invalid in [dict(entry(row),alternation="Regular"),dict(entry(row),evidence="")]:
            with self.assertRaisesRegex(ValueError,"둘러"):
                render([invalid])

    def test_independent_link_and_competitor(self):
        row = dict(first="잡다",link="잡아",flags="composition")
        card = dict(first_ids="stdict:1",head_ids="stdict:2",classes="inferred",alternative="단일")
        self.assertEqual(predict(row,card),[False,True,True,True,True])
        self.assertFalse(predict(row,dict(card,alternative="동형:잡으다"))[-1])
        self.assertFalse(predict(row,dict(card,first_ids="-"))[-1])
        self.assertFalse(predict(dict(row,flags="missing-vv"),card)[-1])
        # 같은 키를 두 번 판정한 입력은 덮어쓰기 전에 거절한다.
        with self.assertRaisesRegex(ValueError,"sample"):
            unique([dict(id="sample"),dict(id="sample")])

    def test_changed_source_requires_review(self):
        with tempfile.TemporaryDirectory() as directory:
            a,b = (Path(directory)/s for s in ("a","b"))
            for path, source in ((a,"stdict:1"),(b,"stdict:2")):
                write_table(path,"whole first link head source_ids",
                            [("잡아먹다","잡다","잡아","먹다",source)])
            self.assertEqual(list(changes(a,b)),[
                ("잡아먹다","잡다","잡아","먹다","source_ids","stdict:1","stdict:2")])

    def test_one_complete_class_and_independent_support(self):
        candidate = dict(whole="걸어가다", first="걷다", link="걸어", head="가다",
                         offset="2", rules="DToL", alternatives="1", runtime="True")
        records = {"걷다": [{}], "가다": [{}],
                   "걸어가다": [dict(source="stdict", raw="걸어-가다01", forms="걸어가니")]}
        forms = defaultdict(lambda: defaultdict(lambda: defaultdict(set)))
        forms["걷다"]["DToL"]["link"].add("걸어")
        for state, surface in (("base", "가다"), ("link", "가"), ("past", "갔다"), ("modifier", "가는")):
            forms["가다"]["regular"][state].add(surface)
            forms["걸어가다"]["regular"][state].add("걸어"+surface)
        segments = defaultdict(set)

        def reasons():
            return classify(candidate, records, forms, segments, set())[0]

        # 같은 연결형의 다른 어간에 대한 분절만 주면 구성 미확인이다.
        segments["걸다", "가다"].add(("1", "걸어갔다"))
        self.assertEqual(reasons(), ["composition"])
        segments["걷다", "가다"].add(("2", "걸어갔다"))
        self.assertEqual(reasons(), [])
        # 관형형을 다른 활용 부류로 옮겨 잘못된 교차 결합을 검출한다.
        forms["걸어가다"]["other"]["modifier"] = forms["걸어가다"]["regular"].pop("modifier")
        self.assertEqual(reasons(), ["inflection"])
        records["걸어가다"].append(dict(source="stdict", raw="걸-어가다02", forms=""))
        self.assertIn("conflict", reasons())
        self.assertEqual(matrix([("0-15", "9-15")]), (0, 1, 1, 0))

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
        for rows in ([row, row], [row, dict(row, alternation="DToL")], [dict(row, source="")]):
            with self.assertRaisesRegex(ValueError, "갈아"):
                render(rows)
        other = dict(row, head="타다", source="stdict:3:5")
        self.assertEqual(render([other, row]), render([row, other]))
