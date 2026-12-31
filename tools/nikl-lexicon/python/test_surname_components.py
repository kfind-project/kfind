from pathlib import Path
import sys
import unittest
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from surname_components import regenerate  # noqa: E402


def item(code, head, meaning, pos="명사", grammar=""):
    return ElementTree.fromstring(
        f"<item><target_code>{code}</target_code><word_info><word>{head}</word>"
        f"<pos_info><pos>{pos}</pos><comm_pattern_info><grammar_info>"
        f"<grammar>{grammar}</grammar></grammar_info><sense_info>"
        f"<definition>{meaning}</definition></sense_info></comm_pattern_info>"
        "</pos_info></word_info></item>"
    )


class SurnameComponentsTest(unittest.TestCase):
    row = "한씨,0,0,0,NNP,stdict:1|9,F,한씨,Compound,NNP,XSN,한/NNP/인명+씨/XSN/*\n"
    names = [
        item(1, "한10", "우리나라의 성(姓)의 하나."),
        item(3, "한02", "우리나라 성(姓)의 하나. 본관 정보."),
        item(2, "예08", "우리나라 성의 하나."),
        item(4, "한01", "하나의."),
        item(5, "예09", "우리나라 성의 하나.", "관형사"),
    ]
    suffix = item(9, "-씨07", "‘그 성씨 자체’, ‘그 성씨의 가문이나 문중’의 뜻을 더하는 접미사.",
                  "접사", "인명에서 성을 나타내는 명사 뒤에 붙어")

    def test_order_homonyms_and_preserve_other_components(self):
        table = "# 출처\n" + self.row + "# 다른 성분\n별자리,0\n"
        expected = ("# 출처\n"
                    "예씨,0,0,0,NNP,stdict:2|9,F,예씨,Compound,NNP,XSN,예/NNP/인명+씨/XSN/*\n"
                    "한씨,0,0,0,NNP,stdict:3|1|9,F,한씨,Compound,NNP,XSN,한/NNP/인명+씨/XSN/*\n"
                    "# 다른 성분\n별자리,0\n")
        self.assertEqual(regenerate(table, [*self.names, self.suffix]), expected)
        self.assertEqual(regenerate(expected, [self.suffix, *reversed(self.names)]), expected)

    def test_require_suffix_with_its_own_grammar(self):
        wrong = item(8, "-씨", "성씨의 가문이나 문중", "접사", "일부 명사 뒤")
        with self.assertRaisesRegex(ValueError, "접미사 근거"):
            regenerate(self.row, [*self.names, wrong])

    def test_do_not_replace_unrelated_rows(self):
        with self.assertRaisesRegex(ValueError, "다른 성분"):
            regenerate(self.row + "다른말,0\n" + self.row, [*self.names, self.suffix])
