from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from xml.etree.ElementTree import fromstring

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from attached_noun_components import attached_noun, components  # noqa: E402


def noun(word, origin, code, pos="명사"):
    return fromstring(f"""<item><target_code>{code}</target_code>
      <wordInfo><word>{word}</word><original_language_info>
      <original_language>{origin}</original_language></original_language_info></wordInfo>
      <senseInfo><pos>{pos}</pos></senseInfo></item>""")


class AttachedNounTest(unittest.TestCase):
    def test_sense_needs_both_grammar_and_spelling(self):
        xml = """<item><word_info><word>직06</word><original_language_info>
          <original_language>職</original_language></original_language_info>
          <pos_info><pos>명사</pos><comm_pattern_info><sense_info>
          <sense_code>42</sense_code><sense_grammar_info><grammar>일부 명사 뒤에 붙어</grammar>
          </sense_grammar_info></sense_info></comm_pattern_info></pos_info>
          <study_info><study_def>앞말에 붙여 쓴다.</study_def></study_info></word_info></item>"""
        self.assertEqual(attached_noun([fromstring(xml)], "42"), ("직", "職"))
        # 다른 뜻이나 띄어 쓰는 용법은 붙임 성분의 근거로 쓸 수 없다.
        with self.assertRaisesRegex(ValueError, "대상 명사의 뜻"):
            attached_noun([fromstring(xml)], "43")
        with self.assertRaisesRegex(ValueError, "결합 조건"):
            attached_noun([fromstring(xml.replace("붙여 쓴다", "띄어 쓴다"))], "42")

    def test_aligned_compound_and_competing_origins(self):
        rows = [
            noun("연구-직", "硏究職", "12"),
            noun("연구-직", "硏究職", "9"),
            noun("조-직", "組織", "3"),
            noun("감독직", "監督職", "4"),
            noun("행정-직", "行政職", "5", "접사"),
            noun("간부-직", "幹部職", "6"),
        ]
        with TemporaryDirectory() as directory:
            path = Path(directory) / "NNG.csv"
            path.write_text(
                "간부직,0,0,0,NNG,*,T,간부직,Compound,*,*,간부/NNG/*+직/NNG/*\n",
                encoding="utf-8",
            )
            expected = ["연구직,0,0,0,NNG,opendict:9,T,연구직,Compound,NNG,NNG,연구/NNG/*+직/NNG/*\n"]
            self.assertEqual(list(components(rows, path, "직", "職")), expected)
            self.assertEqual(list(components(reversed(rows), path, "직", "職")), expected)
