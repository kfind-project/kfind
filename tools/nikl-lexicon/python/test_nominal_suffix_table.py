import sys
import unittest
from pathlib import Path
from xml.etree.ElementTree import fromstring

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from nominal_suffix_table import (  # noqa: E402
    bound_suffix_readings, consistent_suffix, open_reading, role_examples,
)


class NominalSuffixTableTest(unittest.TestCase):
    def test_bound_suffix_requires_affix_and_excludes_independent_origin(self):
        rows = [
            ("가", "-가", "歌", {"접사"}, "428"),
            ("가", "가", "家", {"명사"}, "419"),
            ("본사가", "본사-가", "本事歌", {"명사"}, "155093"),
            ("권주가", "권주-가", "勸酒歌", {"명사"}, "41968"),
        ]
        self.assertEqual(bound_suffix_readings(rows, "가", "歌"),
                         {"본사가": ["155093"], "권주가": ["41968"]})
        self.assertEqual(bound_suffix_readings(rows[1:], "가", "歌"), {})
        # 같은 원어의 독립 명사가 경합하는 가상 판본을 대조한다.
        rows.append(("가", "가", "歌", {"명사"}, "conflict"))
        self.assertEqual(bound_suffix_readings(rows, "가", "歌"), {})

    def test_conflicts_are_local_to_the_joined_spelling(self):
        rows = [
            ("도안화", "도안-화", "圖案化", {"명사"}, "1"),
            ("도안화", "도안-화", "圖案畫", {"명사"}, "2"),
            ("성문화", "성문-화", "成文化", {"명사"}, "3"),
            ("성문화", "성문-화", "聲門化", {"명사"}, "4"),
            ("성문화", "성 문화", "性文化", set(), "5"),
            ("결정화", "결정화", "決定畫", {"명사"}, "6"),
            ("개인화", "개인-화", "個人化", {"명사", "부사"}, "7"),
        ]
        found, conflicts = consistent_suffix(rows, "화", {"化"}, {row[0] for row in rows})
        self.assertEqual(conflicts, {"도안화", "결정화", "개인화"})
        self.assertEqual(set(found) - conflicts, {"성문화"})
        self.assertEqual(found["성문화"], ["3", "4"])

    def test_mixed_origin_uses_last_part(self):
        item = fromstring("""<item><target_code>1</target_code><wordInfo>
          <word>가스-화</word>
          <original_language_info><original_language>gas</original_language></original_language_info>
          <original_language_info><original_language>化</original_language></original_language_info>
          </wordInfo><senseInfo><pos>명사</pos></senseInfo></item>""")
        rows = [open_reading(item)]
        self.assertEqual(consistent_suffix(rows, "화", {"化"}, {"가스화"}), ({"가스화": ["1"]}, set()))

    def test_role_sources_require_origin_or_attested_segmentation(self):
        item = fromstring("""<LexicalEntry><feat att="partOfSpeech" val="접사"/>
          <Lemma><feat att="writtenForm" val="-원"/></Lemma><feat att="origin" val="員"/>
          <Sense><SenseExample><feat att="example" val="연구원"/></SenseExample></Sense>
          </LexicalEntry>""")
        row = "책임기술원,0,0,0,NNG,source,T,책임기술원,Compound,NNG,XSN,책임/NNG/*+기술/NNG/*+원/XSN/*"
        self.assertEqual(role_examples([item], [], {"-원": {"院"}}), set())
        self.assertEqual(
            role_examples([item], [["# 출처"], row.split(",")], {"-원": {"員"}}),
            {"연구원", "기술원"},
        )
        # 명사로 표시된 끝 성분을 접미사 근거로 잘못 읽는지 검사한다.
        noun = row.replace("원/XSN/", "원/NNG/")
        self.assertEqual(role_examples([], [noun.split(",")], {"-원": {"員"}}), set())
