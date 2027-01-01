from pathlib import Path
import sys
import unittest
from unittest.mock import patch
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from nominal_boundaries import Catalog, particle_loans  # noqa: E402


class NominalBoundaryTest(unittest.TestCase):
    def setUp(self):
        self.data = Catalog()

    def noun(self, word, origin, category="한자어"):
        self.data.record("stdict", "1", word, {"명사"}, "단어", category, origin)

    def test_partial_particle_requires_independent_loan_origins(self):
        for source in ("stdict", "opendict"):
            for word, origin in [("니트로", "nitro"), ("니트", "knit")]:
                self.data.record(source, "1", word, {"명사"}, "단어", "외래어", origin)
        self.assertEqual(list(particle_loans(self.data, {"로"})), [])
        self.noun("니트로-벤젠", "nitrobenzene", "외래어")
        self.assertEqual([(w, i) for w, i, *_ in particle_loans(self.data, {"로"})],
                         [("니트로", 2)])
        self.assertEqual(list(particle_loans(self.data, {"으로"})), [])
        # 짧은 명사의 다른 원어가 전체 표기에 대응하면 경계를 열어 둔다.
        self.noun("니트", "nit", "외래어")
        self.assertEqual(list(particle_loans(self.data, {"로"})), [])

    def test_letter_names_require_matching_case_and_definition(self):
        definition = "영어 알파벳의 열여덟 번째 자모 이름."
        self.data.letter("1", "알", "R|/|r", definition)
        self.data.letter("2", "아르", "R|/|r", definition)
        self.data.letter("3", "시", "C|/|c", "서양 음악의 칠음 체계에서, 첫 번째 음이름.")
        self.data.letter("4", "이", "E|/|f", definition)
        self.assertEqual(self.data.letter_names, {("알", "R"): "1", ("아르", "R"): "2"})

    def test_numeral_prefix_requires_consensus_across_homographs(self):
        constraint = "대다수 한자어 수사 앞에 붙"
        self.data.prefix("stdict", "1", "제-20", "第", [constraint + "어"])
        self.data.prefix("opendict", "2", "제-", "第", [constraint + "어"])
        self.assertEqual(list(self.data.restricted_prefixes()), [])
        self.data.prefix("krdict", "3", "제-", "第", [constraint + "는다. "])
        self.assertEqual(list(self.data.restricted_prefixes()), [
            ("제", {"stdict": "1", "opendict": "2", "krdict": "3"}),
        ])
        # 같은 표기에 일반 명사도 허용하는 분석이 있으면 제약을 공유할 수 없다.
        self.data.prefix("stdict", "4", "제-21", "", ["일부 명사 앞에 붙어"])
        self.assertEqual(list(self.data.restricted_prefixes()), [])

    def test_prefix_requires_matching_origin_and_unrestricted_noun_class(self):
        condition = "고유 명사를 포함하는 대다수 명사 앞에 붙"
        self.data.prefix("stdict", "1", "대-01", "對", [condition + "어"])
        self.data.prefix("opendict", "2", "대-", "對", [condition + "어"])
        self.data.prefix("krdict", "3", "대-", "大", [condition + "는다."])
        self.data.prefix("krdict", "4", "대-", "對", ["일부 명사 앞에 붙는다."])
        self.assertEqual(list(self.data.prefix_evidence("대공방어")), [])
        self.data.prefix("krdict", "5", "대-", "對", [condition + "는다."])
        self.assertEqual(list(self.data.prefix_evidence("대공방어")), ["1:1:2:5"])
        self.assertEqual(list(self.data.prefix_evidence("상대방")), [])

    def test_reply_is_evidence_but_turns_cannot_be_joined(self):
        for source in ("stdict", "opendict"):
            for word, origin in [("학교^생활", "學校生活"), ("생활^비용", "生活費用")]:
                self.data.record(source, "1", word, set(), "구", "한자어", origin)
        for word, origin in [("학교", "學校"), ("생활", "生活"), ("비용", "費用")]:
            self.noun(word, origin)
        item = ElementTree.fromstring("""
            <LexicalEntry val="5">
              <Lemma><feat att="writtenForm" val="알다"/></Lemma>
              <Sense><SenseExample>
                <feat att="example" val="무슨 생활"/>
                <feat att="example" val="비용 말고 학교 생활"/>
              </SenseExample></Sense>
            </LexicalEntry>""")
        with patch("nominal_boundaries.entries", side_effect=[[], [], [item]]):
            self.data.read(None)
        self.assertEqual(self.data.phrase("학교생활")[2]["krdict"], "5")
        self.assertIsNone(self.data.phrase("생활비용"))

    def test_spacing_alone_does_not_supply_a_decomposition(self):
        for source in ("stdict", "opendict"):
            self.data.record(source, "2", "학교^생활", set(), "구", "한자어", "學校生活")
        self.assertIsNone(self.data.phrase("학교생활"))
        self.noun("학교", "學校")
        self.noun("생활", "生活")
        self.assertIsNone(self.data.phrase("학교생활"))
        self.data.examples["학교생활", ("학교", "생활")] = "3"
        self.assertEqual(self.data.phrase("학교생활")[0], [0, 2, 4])
        self.noun("학교생-활", "學校生活")
        self.assertIsNone(self.data.phrase("학교생활"))

    def test_loan_requires_an_incompatible_origin_and_unanchored_name(self):
        for source in ("stdict", "opendict"):
            self.data.record(source, "1", "가스펠", {"명사"}, "단어", "외래어", "gospel")
        self.noun("가스", "gas", "외래어")
        origin, _ = self.data.loan("가스펠")
        nodes = {(0, 2): {"NNG"}, (2, 3): {"NNP"}}
        self.assertEqual(list(self.data.cuts("가스펠", origin, nodes)), [(2, "가스", "펠")])
        self.assertFalse(list(self.data.cuts("가스펠", "gasx", nodes)))
        self.assertFalse(list(self.data.cuts("가스펠", "xgasy", nodes)))
        self.data.constituents.add("펠")
        self.assertFalse(list(self.data.cuts("가스펠", origin, nodes)))
        self.data.constituents.clear()
        nodes[2, 3].add("NNG")
        self.assertFalse(list(self.data.cuts("가스펠", origin, nodes)))
        nodes[2, 3].remove("NNG")
        self.noun("펠", "fell", "외래어")
        self.assertFalse(list(self.data.cuts("가스펠", origin, nodes)))

    def test_origin_composition_is_protected(self):
        for source in ("stdict", "opendict"):
            self.data.record(source, "1", "북카페", {"명사"}, "단어", "외래어", "bookcafe")
        self.noun("북", "book", "외래어")
        self.noun("카페", "cafe", "외래어")
        self.assertIsNone(self.data.loan("북카페"))
