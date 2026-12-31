import sys
import unittest
from pathlib import Path
from xml.etree.ElementTree import fromstring

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from nominal_suffix_table import consistent_suffix, open_reading, role_examples  # noqa: E402


class NominalSuffixTableTest(unittest.TestCase):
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
