import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

from nikl_import import opendict_record, stdict_record
from nikl_voice import (
    VoiceIndex, alternating_target, bieup_targets, compound_relations,
    confirmed_vowel_roots, contracted_ae_e_target, contracted_i_targets, contracted_ou_target,
    regular_targets, reu_target,
    rieul_targets, vowel_causative_target, wi_targets, write_voice_senses,
)


class VoiceTests(unittest.TestCase):
    def test_gi_requires_both_sources_to_agree_on_voice(self):
        passive = ("품다", "VV", "품기다", "피동", "30797", "27497", "규칙")
        causative = ("짖다", "VV", "짖기다", "사동", "370805", "582882", "규칙")
        self.assertIn("품기다", regular_targets("품다", ("품어", "품으니", "품는")))
        self.assertIn("짖기다", regular_targets("짖다", ("짖어", "짖으니", "짖는")))
        standard = {passive: (("499901", "357141"), False),
                    causative: (("483409", "321961"), False)}
        opened = {edge: (edge[4:6], False) for edge in standard}
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "voice-senses.tsv"
            write_voice_senses(path, standard, opened, [])
            self.assertEqual({line.split("\t")[2] for line in path.read_text().splitlines()[1:]},
                             {"품기다", "짖기다"})
            # 같은 뜻 번호라도 한쪽 방향이 다르면 해당 결과만 제외한다.
            opened[(*causative[:3], "피동", *causative[4:])] = opened.pop(causative)
            write_voice_senses(path, standard, opened, [])
            self.assertEqual([line.split("\t")[2] for line in path.read_text().splitlines()[1:]],
                             ["품기다"])

    def test_o_shorts_keep_the_direction_of_the_full_sense(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index in (standard, opened):
            index.bases["29235"] = ("149229", "보다", "VV", ("보이다",), "ㅗ", "눈으로 보다")
            for kind, full, short in (("피동", "370878", "370741"), ("사동", "30269", "30305")):
                index.links.add((full, full, "보이다", "29235", "보다", kind, "시각"))
                index.shorts[full, "보이다"] = {("뵈다", short, short)}
                index.backlinks.add((full, short))
                index.vowel_shorts.add(("뵈다", short, short))

        def directions():
            left, right = standard.aligned_edges(opened)
            return {(k[3], k[5]) for k in left.keys() & right.keys() if k[6] == "준말"}

        self.assertEqual(directions(), {("피동", "370741"), ("사동", "30305")})
        # 피동 본말에서 사동 준말로 향하는 참조는 사동의 역참조를 대신할 수 없다.
        opened.backlinks.remove(("30269", "30305"))
        opened.backlinks.add(("370878", "30305"))
        self.assertEqual(directions(), {("피동", "370741")})

    def test_o_compound_short_requires_the_same_root_voice(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index in (standard, opened):
            index.bases["110212"] = ("403817", "깔보다", "VV", ("깔보이다",), "ㅗ", "얕보다")
            index.links.add(("53623", "379442", "깔보이다", "110212", "깔보다", "피동", "무시당하다"))
            index.shorts["379442", "깔보이다"] = {("깔뵈다", "110214", "52274")}
            index.backlinks.add(("379442", "110214"))
            index.vowel_shorts.add(("깔뵈다", "110214", "52274"))
            index.bases["29235"] = ("149229", "보다", "VV", ("보이다",), "ㅗ", "눈으로 보다")
            index.links.add(("145776", "30269", "보이다", "29235", "보다", "사동", "보게 하다"))

        def shorts():
            left, right = standard.aligned_edges(opened)
            return {k[2] for k in left.keys() & right.keys() if k[6] == "준말"}

        # 후행 어근에 사동만 있으면 전체 동사의 피동 준말을 확정할 수 없다.
        self.assertEqual(shorts(), set())
        for index in (standard, opened):
            index.links.add(("436212", "370878", "보이다", "29235", "보다", "피동", "눈에 띄다"))
        self.assertEqual(shorts(), {"깔뵈다"})

    def test_yeo_passive_shorts_require_matching_senses(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index in (standard, opened):
            for source, full, short, lemma, reduced in (
                ("407278", "406873", "26773", "펴다", "폐다"),
                ("410167", "298073", "299164", "켜다", "키다"),
            ):
                target = lemma[:-1] + "이다"
                index.bases[source] = (source, lemma, "VV", (target,), "ㅕ", "행위")
                index.links.add((full, full, target, source, lemma, "피동", "대상의 변화"))
                index.shorts[full, target] = {(reduced, short, short)}
                index.backlinks.add((full, short))
                index.vowel_shorts.add((reduced, short, short))

        def shorts():
            left, right = standard.aligned_edges(opened)
            return {k[2] for k in left.keys() & right.keys() if k[6] == "준말"}

        self.assertEqual(shorts(), {"폐다", "키다"})
        # 나무를 켜는 뜻에서 온 역참조로 갈증의 준말을 승인할 수 없다.
        opened.backlinks.remove(("298073", "299164"))
        opened.backlinks.add(("597647", "299164"))
        self.assertEqual(shorts(), {"폐다"})

    def test_ae_passive_short_preserves_distinct_full_verbs(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index in (standard, opened):
            for source, full, short, lemma, pattern in (
                ("214223", "31788", "214276", "싸다", "ㅏ"),
                ("214063", "214065", "501521", "쌓다", "규칙"),
            ):
                target = lemma[:-1] + "이다"
                index.bases[source] = (source, lemma, "VV", (target,), pattern, "행위")
                index.links.add((full, full, target, source, lemma, "피동", "대상의 변화"))
                index.shorts[full, target] = {("쌔다", short, short)}
                index.backlinks.add((full, short))
                index.vowel_shorts.add(("쌔다", short, short))

        def sources():
            left, right = standard.aligned_edges(opened)
            return {k[0] for k in left.keys() & right.keys() if k[2] == "쌔다"}

        self.assertEqual(sources(), {"싸다", "쌓다"})
        # 역참조가 흔하다는 뜻을 가리키면 쌓이다와 연결할 수 없다.
        opened.backlinks.remove(("214065", "501521"))
        opened.backlinks.add(("214065", "485699"))
        self.assertEqual(sources(), {"싸다"})

    def test_ui_short_preserves_source_pos_and_full_sense(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index in (standard, opened):
            index.bases["375365"] = ("419352", "뜨다", "VA", ("띄우다",), "모음 교체", "거리가 멀다.")
            index.links.add(("99734", "753", "띄우다", "375365", "뜨다", "사동", "거리를 멀게 하다."))
            index.shorts["753", "띄우다"] = {("띄다", "493182", "99218")}
            index.backlinks.add(("753", "493182"))
            index.vowel_shorts = {("띄다", "493182", "99218")}

        def derived():
            left, right = standard.aligned_edges(opened)
            return {k for k in left.keys() & right.keys() if k[-1] == "준말"}

        self.assertEqual(derived(), {("뜨다", "VA", "띄다", "사동", "375365", "493182", "준말")})
        # 시간 간격 뜻은 같은 표제어지만 공간 간격의 준말을 지시하지 않는다.
        opened.backlinks = {("39336", "493182")}
        self.assertFalse(derived())
        opened.backlinks.add(("753", "493182"))
        opened.vowel_shorts.clear()
        self.assertFalse(derived())

    def test_missing_particle_needs_an_exact_open_reference(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index in (standard, opened):
            index.bases["491604"] = ("81438", "대지르다", "VV", ("대질리다",), "르", "맞서다.")
        item = ET.fromstring("""<item><target_code>81464</target_code>
            <word_info><word_unit>단어</word_unit><word>대질리다</word>
            <pos_info><pos>동사</pos><sense_info>
              <sense_code>124670</sense_code><type>일반어</type>
              <definition_original><![CDATA[부딪히다. ‘<sense_no>491604</sense_no>대지르다’피동사.]]></definition_original>
            </sense_info></pos_info></word_info></item>""")
        standard.observe(item, stdict_record(item))
        self.assertFalse(standard.edges())
        link = ("124670", "124670", "대질리다", "491604", "대지르다", "피동", "부딪히다.")
        opened.links.add(link)
        key = ("대지르다", "VV", "대질리다", "피동", "491604", "124670", "르")
        self.assertEqual(set(standard.aligned_edges(opened)[0]), {key})
        # 뜻 번호, 표기, 방향, 풀이 중 하나라도 다르면 생략된 참조를 복원하지 않는다.
        for i, value in enumerate(("1", "다질리다", "2", "다지르다", "사동", "맞서다."), 1):
            opened.links = {link[:i] + (value,) + link[i+1:]}
            self.assertFalse(standard.aligned_edges(opened)[0])

    def test_reu_adjective_requires_a_causative_sense(self):
        item = ET.fromstring("""<item><target_code>152356</target_code>
            <word_info><word_unit>단어</word_unit><word>부르다</word>
            <conju_info>
              <conjugation_info><conjugation>부르니</conjugation></conjugation_info>
              <conjugation_info><conjugation>불러</conjugation></conjugation_info>
            </conju_info>
            <pos_info><pos>형용사</pos><sense_info>
              <sense_code>11746</sense_code><type>일반어</type>
              <definition>배 속이 꽉 찬 느낌이 있다.</definition>
            </sense_info></pos_info></word_info></item>""")
        index = VoiceIndex(True)
        index.observe(item, stdict_record(item))
        # 동형 동사의 피동이나 뜻 번호가 다른 사동은 형용사에 연결하지 않는다.
        for sense, kind in (("11746", "사동"), ("11746", "피동"), ("42281", "사동")):
            index.links = {("155199", "534235", "불리다", sense, "부르다", kind, "먹게 하다.")}
            self.assertEqual(bool(index.edges()), (sense, kind) == ("11746", "사동"))

    def test_short_form_reference_units(self):
        item = ET.fromstring("""<item><target_code>224578</target_code>
            <word_info><word_unit>단어</word_unit><word>어긋물다</word>
            <conju_info>
              <conjugation_info><conjugation>어긋물어</conjugation></conjugation_info>
              <conjugation_info><conjugation>어긋무니</conjugation></conjugation_info>
              <conjugation_info><conjugation>어긋무오</conjugation></conjugation_info>
            </conju_info>
            <pos_info><pos>동사</pos><sense_info>
              <sense_code>224337</sense_code><type>일반어</type>
              <definition>서로 어긋나게 물다.</definition>
              <lexical_info><unit>의미</unit><type>준말</type>
                <link_target_code>222628</link_target_code></lexical_info>
            </sense_info></pos_info></word_info></item>""")
        index = VoiceIndex(True)
        index.observe(item, stdict_record(item))
        self.assertEqual(index.backlinks, {("224337", "222628")})
        self.assertFalse(index.word_backlinks)

    def test_short_forms_require_matching_full_senses_and_backlinks(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index, number, code in ((standard, "30819", "441495"), (opened, "29914", "29914")):
            index.bases["29884"] = ("435776", "빼앗다", "VV", ("빼앗기다",), "규칙", "가져가다.")
            index.bases[number] = (code, "뺏다", "VV", ("뺏기다",), "규칙", "준말")
            index.links.add(("436171", "12483", "빼앗기다", "29884", "빼앗다", "피동", "잃다."))
            index.shorts["29884", "빼앗다"] = {("뺏다", number, code)}
            index.shorts["12483", "빼앗기다"] = {("뺏기다", "515874", "441119" if index.standard else "515874")}
        standard.word_backlinks.add(("435776", "441495"))
        standard.backlinks.add(("12483", "515874"))
        opened.backlinks.update({("29884", "29914"), ("12483", "515874")})

        def common():
            left, right = standard.aligned_edges(opened)
            return {k: (left[k][0], right[k][0]) for k in left.keys() & right.keys() if k[-1] == "준말"}

        self.assertEqual(common(), {
            ("뺏다", "VV", "뺏기다", "피동", "29914", "515874", "준말"):
                (("441495", "441119"), ("29914", "515874"))
        })
        # 표제어와 뜻 번호가 뒤바뀌거나 역지시가 없으면 본말의 관계가 있어도 보류한다.
        standard.backlinks.clear()
        standard.word_backlinks.add(("12483", "515874"))
        self.assertFalse(common())
        standard.backlinks.add(("12483", "515874"))
        opened.backlinks.remove(("29884", "29914"))
        self.assertFalse(common())
        opened.backlinks.add(("29884", "29914"))
        # 한 표제어의 다른 뜻을 본말의 원뜻에 중복 연결하면 유일한 대응을 정할 수 없다.
        opened.shorts["29884", "빼앗다"].add(("뺏다", "30819", "30819"))
        opened.bases["30819"] = ("30819", "뺏다", "VV", ("뺏기다",), "규칙", "다른 뜻")
        opened.backlinks.add(("29884", "30819"))
        self.assertFalse(common())

    def test_shared_result_uses_the_common_pattern_containing_the_sense(self):
        index = VoiceIndex(True)
        for word, code, forms, pattern, number, definition, link in (
            ("까부르다", "400607", ("까불러", "까부르니"), "400607001001", "30405",
             "키를 흔들다.", """<lexical_info><unit>공통 문형</unit><type>준말</type>
             <link_target_code>53296001001</link_target_code></lexical_info>"""),
            ("까불다02", "53296", ("까부니",), "53296001001", "30370",
             "‘<sense_no>30405</sense_no>까부르다’의 준말.", ""),
        ):
            conjugations = "".join(
                f"<conjugation_info><conjugation>{form}</conjugation></conjugation_info>"
                for form in forms
            )
            item = ET.fromstring(f"""<item><target_code>{code}</target_code>
                <word_info><word_unit>단어</word_unit><word>{word}</word>
                <conju_info>{conjugations}</conju_info>
                <pos_info><pos>동사</pos><comm_pattern_info>
                <comm_pattern_code>{pattern}</comm_pattern_code>{link}
                <sense_info><sense_code>{number}</sense_code><type>일반어</type>
                <definition_original><![CDATA[{definition}]]></definition_original>
                </sense_info></comm_pattern_info></pos_info></word_info></item>""")
            index.observe(item, stdict_record(item))
        self.assertEqual(index.pattern_backlinks, {("30405", "53296001001")})
        self.assertEqual(index.rieul_shorts, {("까불다", "30370", "53296"): "53296001001"})

    def test_reu_and_rieul_share_a_result_only_for_a_linked_short_sense(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)
        for index in (standard, opened):
            index.bases["30405"] = ("400607", "까부르다", "VV", ("까불리다",), "르", "키를 흔들다.")
            index.links.add(("403730", "334069", "까불리다", "30405", "까부르다", "피동", "겨가 날리다."))
            # 본말과 풀이가 같은 사동은 논항 변화를 판정할 수 없다.
            index.links.add(("53709", "30371", "까불리다", "30405", "까부르다", "사동", "키를 흔들다."))
            short = ("까불다", "30370", "53296")
            index.shorts["30405", "까부르다"] = {short}
            index.rieul_shorts[short] = "53296001001" if index.standard else None
        standard.pattern_backlinks.add(("30405", "53296001001"))
        opened.backlinks.add(("30405", "30370"))

        def shared():
            left, right = standard.aligned_edges(opened)
            return {k for k in left.keys() & right.keys() if k[-1] == "준말"}

        self.assertEqual(shared(), {("까불다", "VV", "까불리다", "피동", "30370", "334069", "준말")})
        # 어느 한 판본이라도 ㄹ 탈락형 또는 역참조가 없으면 자동 생성하지 않는다.
        opened.rieul_shorts.clear()
        self.assertFalse(shared())
        opened.rieul_shorts[short] = None
        standard.pattern_backlinks.clear()
        # 같은 단어라도 다른 공통 문형에 속한 준말로 연결하지 않는다.
        standard.pattern_backlinks.add(("30405", "53296001002"))
        self.assertFalse(shared())

    def test_extra_sense_ordinal_must_match_the_referenced_group(self):
        def add(index, number, word, forms, definition):
            conjugations = "".join(
                f"<conjugation_info><conjugation>{form}</conjugation></conjugation_info>"
                for form in forms
            )
            item = ET.fromstring(f"""<item><target_code>{number}</target_code>
                <group_order>2</group_order>
                <wordInfo><word_unit>어휘</word_unit><word>{word}</word>
                <conju_info>{conjugations}</conju_info></wordInfo>
                <senseInfo><pos>동사</pos><type>일반어</type>
                <definition_original><![CDATA[{definition}]]></definition_original>
                </senseInfo></item>""")
            index.observe(item, opendict_record(item))

        index = VoiceIndex(False)
        add(index, "1", "훑다", ("훑어", "훑으니", "훑는"), "씻어 내다.")
        for number, word in [("2", "훑다「2」"), ("3", "훑다「1」"), ("4", "홅다「2」")]:
            add(index, number, "훑이다", ("훑여", "훑이니"),
                f"‘<sense_no>1</sense_no>{word}’의 피동사.")
        self.assertEqual(set(index.edges()), {("훑다", "VV", "훑이다", "피동", "1", "2", "규칙")})

        # 어휘 뒤의 표지 한 개만 허용한다. 잘못된 원뜻과 내부·중복 표지는 거부한다.
        add(index, "5", "물먹다", ("물먹어", "물먹으니", "물먹는"), "시험에 떨어지다.")
        for number, ref, word in [("6", "5", "물먹다_"), ("7", "5", "물_먹다"),
                                  ("8", "5", "물먹다__"), ("9", "1", "물먹다_"),
                                  ("10", "5", "물먹다「2」_")]:
            add(index, number, "물먹이다", ("물먹여", "물먹이니"),
                f"‘<sense_no>{ref}</sense_no>{word}’의 사동사.")
        self.assertEqual({k for k in index.edges() if k[2] == "물먹이다"},
                         {("물먹다", "VV", "물먹이다", "사동", "5", "6", "규칙")})

    def test_single_regular_verbs_preserve_distinct_voice_senses(self):
        edges = {}
        for stem, kind, code in [("핥", "피동", "2"), ("핥", "사동", "3"),
                                 ("밭", "사동", "4"), ("훑", "피동", "5"),
                                 ("박", "사동", "6"), ("엎", "피동", "7")]:
            ending = "어" if stem in ("훑", "엎") else "아"
            forms = (stem + ending, stem + "으니", stem + "는")
            self.assertIn(stem + "이다", regular_targets(stem + "다", forms))
            key = (stem + "다", "VV", stem + "이다", kind, "1", code, "규칙")
            edges[key] = (("10", code + "0"), False)
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "voice-senses.tsv"
            write_voice_senses(path, edges, edges, [])
            self.assertEqual({r.split("\t")[-2] for r in path.read_text().splitlines()[1:]},
                             {"2", "3", "4", "5", "6", "7"})
            write_voice_senses(path, edges, {}, [])
            self.assertEqual(len(path.read_text().splitlines()), 1)

    def test_renumbered_result_needs_unique_direct_definitions(self):
        standard, opened = VoiceIndex(True), VoiceIndex(False)

        def put(index, number, base="문을 닫다.", result="문이 닫히다."):
            index.bases["1"] = ("10", "닫다", "VV", ("닫히다",), "규칙", base)
            index.links.add(("20", number, "닫히다", "1", "닫다", "피동", result))

        put(standard, "2")
        put(opened, "3", result="문이  닫히다.")

        def common():
            left, right = standard.aligned_edges(opened)
            return {key: left[key] for key in left.keys() & right.keys()}

        # 결과 뜻 번호만 이동하면 우리말샘 번호와 표준 단어 ID를 함께 남긴다.
        self.assertEqual(common(), {
            ("닫다", "VV", "닫히다", "피동", "1", "3", "규칙"): (("10", "20"), False)
        })
        for base, result in [("다른 뜻", "문이 닫히다."), ("문을 닫다.", "다른 결과"),
                             ("", "문이 닫히다."), ("문을 닫다.", "")]:
            opened.links.clear()
            put(opened, "3", base, result)
            self.assertFalse(common())
        # 같은 원뜻의 복수 결과, 원뜻 반복, 비어 있는 풀이는 연결하지 않는다.
        for result in ("문이 닫히다.", "문을 닫다.", ""):
            standard.links.clear()
            opened.links.clear()
            put(standard, "2", result=result)
            put(opened, "3", result=result)
            if result == "문이 닫히다.":
                put(opened, "4")
            self.assertFalse(common())

    def test_ae_e_requires_the_full_and_contracted_forms(self):
        for stem in ("가로채", "걸메", "걸머메", "엇베", "떼"):
            forms = (stem + "어", stem, stem + "니")
            self.assertEqual(contracted_ae_e_target(stem + "다", forms), stem + "이다")
            # 원형·축약형·니 결합형 중 하나가 누락되면 자동 승인을 보류한다.
            for i in range(3):
                self.assertIsNone(contracted_ae_e_target(stem + "다", forms[:i] + forms[i+1:]))
        # 받침 어간에 가상의 세 형태를 갖춰도 ㅐ·ㅔ 모음 어간으로 승인하지 않는다.
        self.assertIsNone(contracted_ae_e_target("맺다", ("맺어", "맺", "맺니")))

    def test_ae_e_u_requires_a_causative_reference(self):
        index = VoiceIndex(True)
        # 같은 표기의 다른 뜻에서 -이- 피동과 -우- 사동이 나온다.
        index.bases["10750"] = ("429852", "베다", "VV", ("베이다", "베우다"), "ㅐ·ㅔ", "자르다.")
        index.bases["168428"] = ("429707", "베다", "VV", ("베이다", "베우다"), "ㅐ·ㅔ", "받치다.")
        index.links = {
            ("141646", "10532", "베이다", "10750", "베다", "피동", "잘리다."),
            ("141630", "168449", "베우다", "168428", "베다", "사동", "받치게 하다."),
            # 잘못된 방향의 -우- 피동은 원뜻 번호가 있어도 배제한다.
            ("141630", "168449", "베우다", "168428", "베다", "피동", "받치게 하다."),
        }
        self.assertEqual({k[2:6] for k in index.edges()}, {
            ("베이다", "피동", "10750", "10532"),
            ("베우다", "사동", "168428", "168449"),
        })

    def test_eu_separates_unchanged_passive_and_changed_causative(self):
        index = VoiceIndex(True)
        # 실제 두 원뜻을 하나의 가상 ID로 묶어 어간별 방향 제약만 검사한다.
        index.bases["1"] = ("10", "되쓰다", "VV", ("되씌우다", "되쓰이다"), "모음 교체", "")
        # 방향을 바꾼 참조는 원래 어간과 교체 어간 모두에서 제외한다.
        index.links = {
            ("11", "2", target, "1", "되쓰다", kind, "")
            for target in ("되쓰이다", "되씌우다") for kind in ("피동", "사동")
        }
        self.assertEqual({(k[2], k[3]) for k in index.edges()}, {("되쓰이다", "피동"), ("되씌우다", "사동")})

    def test_wi_keeps_passive_and_causative_references_separate(self):
        for stem in ("쥐", "할퀴", "뉘"):
            forms = (stem + "어", stem + "니")
            self.assertEqual(wi_targets(stem + "다", forms), (stem + "이다", stem + "우다"))
            # 두 활용 중 하나만 보이는 경우와 받침이 있는 경우를 제외한다.
            for form in forms:
                self.assertFalse(wi_targets(stem + "다", (form,)))
        # 가상 받침 어간에 활용 꼴을 맞춰 주어도 모음 어간으로 인정하지 않는다.
        self.assertFalse(wi_targets("뒹다", ("뒹어", "뒹니")))
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "쥐다", "VV", ("쥐이다", "쥐우다"), "ㅟ", "잡다.")
        index.links = {
            ("11", "2", "쥐이다", "1", "쥐다", "피동", "잡히다."),
            ("12", "3", "쥐이다", "1", "쥐다", "사동", "잡게 하다."),
            # -우- 피동 지시는 일반어 사동을 뒷받침하지 않는다.
            ("13", "4", "쥐우다", "1", "쥐다", "피동", ""),
        }
        self.assertEqual({(key[3], key[5]) for key in index.edges()}, {("피동", "2"), ("사동", "3")})

    def test_cluster_adjective_needs_regular_forms_and_causative_sense(self):
        for stem, ending in [("맑", "아"), ("묽", "어"), ("넓", "어"), ("드넓", "어"),
                             ("얇", "아"), ("얇디얇", "아")]:
            forms = (stem + ending, stem + "으니")
            lemma, target = stem + "다", stem + "히다"
            self.assertEqual(regular_targets(lemma, forms, "VA"), (target,))
            # 한 가지 활용만으로는 규칙 활용 여부를 확정할 수 없다.
            for form in forms:
                self.assertFalse(regular_targets(lemma, (form,), "VA"))
        # 섧다의 ㅂ 불규칙과 ㅑ 뒤의 잘못된 모음 결합은 규칙 활용 근거가 아니다.
        self.assertFalse(regular_targets("섧다", ("설워", "설우니"), "VA"))
        self.assertFalse(regular_targets("얇다", ("얇어", "얇으니"), "VA"))
        # 적히다의 피동 지시를 동형 형용사로 넘기지 않는다.
        targets = regular_targets("적다", ("적어", "적으니"), "VA")
        self.assertEqual(targets, ("적이다",))
        self.assertNotIn("적히다", targets)
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "적다", "VA", targets, "규칙", "수효가 모자라다.")
        index.links.add(("11", "2", "적히다", "1", "적다", "피동", "글이 쓰이다."))
        self.assertFalse(index.edges())
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "맑다", "VA", ("맑히다",), "규칙", "물이 맑다.")
        for kind in ("사동", "피동"):
            # 형용사에 대한 가상의 피동 참조는 거절한다.
            index.links = {("11", "2", "맑히다", "1", "맑다", kind, "물을 맑게 하다.")}
            self.assertEqual(bool(index.edges()), kind == "사동")

    def test_adjective_i_requires_both_regular_forms_and_a_causative(self):
        for stem, ending in [("깊", "어"), ("높", "아"), ("옥", "아"), ("욱", "어")]:
            forms = (stem + ending, stem + "으니")
            lemma, target = stem + "다", stem + "이다"
            self.assertEqual(regular_targets(lemma, forms, "VA"), (target,))
            for form in forms:
                self.assertFalse(regular_targets(lemma, (form,), "VA"))
            index = VoiceIndex(True)
            index.bases["1"] = ("10", lemma, "VA", (target,), "규칙", "원뜻")
            # 동형 동사에서 가능한 피동 참조는 형용사의 사동을 입증하지 않는다.
            for kind in ("사동", "피동"):
                index.links = {("11", "2", target, "1", lemma, kind, "결과")}
                self.assertEqual(bool(index.edges()), kind == "사동")

    def test_chu_requires_regular_stem_and_causative_reference(self):
        for stem, ending, pos in [("뒤늦", "어", "VA"), ("낮", "아", "VA"), ("볼맞", "아", "VV")]:
            forms = [stem + ending, stem + "으니"]
            if pos == "VV":
                forms.append(stem + "는")
            self.assertIn(stem + "추다", regular_targets(stem + "다", forms, pos))
            # 품사별 필수 활용이 빠지면 사동을 생성할 수 없다.
            for i in range(len(forms)):
                self.assertFalse(regular_targets(stem + "다", forms[:i] + forms[i+1:], pos))
        self.assertEqual(regular_targets("갖다", ("갖는",)), ())
        self.assertNotIn("쫓추다", regular_targets("쫓다", ("쫓아", "쫓으니", "쫓는")))
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "볼맞다", "VV", ("볼맞추다",), "규칙", "서로 맞다.")
        # 활용이 같더라도 피동 지시는 -추- 사동의 근거가 아니다.
        for kind in ("사동", "피동"):
            index.links = {("11", "2", "볼맞추다", "1", "볼맞다", kind, "맞추다.")}
            self.assertEqual(bool(index.edges()), kind == "사동")

    def test_i_contraction_checks_direction_and_result_role(self):
        for stem, short in [("덧끼", "덧껴"), ("짊어지", "짊어져"), ("미", "며")]:
            forms = (stem + "어", short, stem + "니")
            self.assertEqual(contracted_i_targets(stem + "다", forms), (stem + "이다", stem + "우다"))
            # 축약과 원형 중 하나라도 확인되지 않으면 후보를 만들지 않는다.
            for i in range(3):
                self.assertEqual(contracted_i_targets(stem + "다", forms[:i] + forms[i+1:]), ())
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "덧끼다", "VV", ("덧끼이다", "덧끼우다"), "ㅣ", "겹쳐 끼다.")
        for target, kind in [("덧끼이다", "피동"), ("덧끼우다", "사동")]:
            # 같은 표기에 반대 방향을 단 참조는 두 결합 모두에서 거절한다.
            for voice in ("피동", "사동"):
                index.links = {("11", "2", target, "1", "덧끼다", voice, "")}
                self.assertEqual(bool(index.edges()), voice == kind)

    def test_ou_contraction_needs_three_forms(self):
        for stem, contracted, vowel in [
            ("선보", "선봐", "ㅗ"), ("맞쪼", "맞쫘", "ㅗ"), ("뒤꼬", "뒤꽈", "ㅗ"),
            ("꾸", "꿔", "ㅜ"), ("엇바꾸", "엇바꿔", "ㅜ"), ("추", "춰", "ㅜ"),
            ("죄", "좨", "ㅚ"), ("윽죄", "윽좨", "ㅚ"), ("쬐", "쫴", "ㅚ"),
        ]:
            forms = (stem + ("아" if vowel == "ㅗ" else "어"), contracted, stem + "니")
            targets = (stem + "이다",)
            if vowel == "ㅜ":
                targets += ({"꾸": "뀌다", "엇바꾸": "엇바뀌다", "추": "취다"}[stem],)
            self.assertEqual(contracted_ou_target(stem + "다", forms), (vowel, targets))
            # 활용 하나가 빠지면 형태 확인이 불완전하다.
            for i in range(3):
                self.assertIsNone(contracted_ou_target(stem + "다", forms[:i] + forms[i+1:]))
        self.assertIsNone(contracted_ou_target("놓다", ("놓아", "놔", "놓으니")))
        # 준말은 원형의 활용을 대신하지 않는다.
        self.assertIsNone(contracted_ou_target("바꾸다", ("바꾸어", "바뀌", "바꾸니")))

    def test_o_contraction_needs_same_voice(self):
        root = ("보다", "VV", "보이다", "피동", "1", "2", "ㅗ")
        compound = ("선보다", "VV", "선보이다", "사동", "3", "4", "ㅗ")
        # 어근의 피동 지시만으로 합성어의 사동을 만들 수 없다.
        self.assertEqual(list(compound_relations([root, compound])), [])
        causative = ("보다", "VV", "보이다", "사동", "1", "5", "ㅗ")
        self.assertEqual(list(compound_relations([root, causative, compound])), [compound])

    def test_vowel_causative_needs_inflection_and_whole_word_reference(self):
        for lemma, form, target in [
            ("안타다", "안타", "안태우다"),
            ("다가서다", "다가서", "다가세우다"),
            ("넘겨쓰다", "넘겨써", "넘겨씌우다"),
        ]:
            ending = lemma[:-1] + "니"
            self.assertEqual(vowel_causative_target(lemma, (ending, form)), target)
            # 원형의 두 활용 중 하나만 있으면 교체를 확정하지 않는다.
            for single in (ending, form):
                self.assertIsNone(vowel_causative_target(lemma, (single,)))
        self.assertIsNone(vowel_causative_target("보다", ("보니", "봐")))
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "다가서다", "VV", ("다가세우다",), "모음 교체", "가까이 서다.")
        # 어근만 지시하거나 피동으로 지시하면 두 경우 모두 제외한다.
        index.links.add(("20", "2", "다가세우다", "1", "서다", "사동", ""))
        index.links.add(("20", "2", "다가세우다", "1", "다가서다", "피동", ""))
        self.assertFalse(index.edges())
        index.links.add(("20", "2", "다가세우다", "1", "다가서다", "사동", ""))
        self.assertEqual(list(index.edges()), [("다가서다", "VV", "다가세우다", "사동", "1", "2", "모음 교체")])

    def test_root_only_confirmation_requires_same_source_sense_and_reverse_link(self):
        def confirmed(number, result, direct):
            key = ("서다", "VV", "세우다", "사동", number, result, "모음 교체")
            return confirmed_vowel_roots({key: (("10", "20"), False)}, direct)

        direct = {("서다", "VV", "세우다")}
        standard = confirmed("1", "2", direct)
        self.assertEqual(standard & confirmed("1", "3", direct), {("서다", "VV", "세우다", "사동", "1")})
        # 다른 원뜻이거나 기초사전의 직접 관계가 빠지면 어근 확인에 쓸 수 없다.
        self.assertFalse(standard & confirmed("4", "2", direct))
        self.assertFalse(standard & confirmed("1", "3", set()))

    def test_li_distinguishes_cluster_verbs_from_rieul_adjectives(self):
        for stem, ending in [("굻", "어"), ("닳", "아"), ("꿰뚫", "어")]:
            forms = (stem + "는", stem + "으니", stem + ending)
            self.assertIn(stem + "리다", regular_targets(stem + "다", forms))
            self.assertFalse(regular_targets(stem + "다", forms, "VA"))
            for i in range(3):
                self.assertFalse(regular_targets(stem + "다", forms[:i] + forms[i+1:]))
        for lemma, forms in [("괄다", ("괄아", "과니", "과오")),
                             ("몽글다", ("몽글어", "몽그니", "몽그오"))]:
            self.assertEqual(rieul_targets(lemma, forms, "VA"), (lemma[:-1] + "리다",))
        self.assertFalse(rieul_targets("괄다", ("괄어", "과니", "과오"), "VA"))

    def test_rieul_causative_needs_alternation_and_direct_reference(self):
        for lemma, forms in [
            ("늘줄다", ("늘줄어", "늘주니", "늘주오")),
            ("모아들다", ("모아들어", "모아드니", "모아드오")),
            ("살다", ("살아", "사니", "사오")),
        ]:
            self.assertEqual(rieul_targets(lemma, forms), (lemma[:-1] + "이다", lemma[:-1] + "리다"))
            # 세 활용 중 하나라도 누락되면 표기만으로 생성하지 않는다.
            for i in range(3):
                self.assertEqual(rieul_targets(lemma, forms[:i] + forms[i+1:]), ())
        self.assertEqual(rieul_targets("듣다", ("들어", "들으니", "듣는")), ())
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "늘줄다", "VV", ("늘줄이다",), "ㄹ", "차차 줄다.")
        # 피동 표지와 다른 원뜻 번호를 개별적으로 거절한다.
        index.links.add(("20", "2", "늘줄이다", "1", "늘줄다", "피동", ""))
        index.links.add(("20", "2", "늘줄이다", "3", "늘줄다", "사동", ""))
        self.assertFalse(index.edges())
        index.links.add(("20", "2", "늘줄이다", "1", "늘줄다", "사동", "차차 줄이다."))
        self.assertEqual(list(index.edges()), [("늘줄다", "VV", "늘줄이다", "사동", "1", "2", "ㄹ")])

    def test_rieul_li_preserves_direction_and_result_sense(self):
        index = VoiceIndex(True)
        forms = ("옹다물어", "옹다무니", "옹다무오")
        targets = rieul_targets("옹다물다", forms)
        index.bases["1"] = ("10", "옹다물다", "VV", targets, "ㄹ", "입을 꼭 다물다.")
        # 뒤 동사만 지시한 결과는 전체 동사의 피동으로 인정하지 않는다.
        index.links.add(("20", "2", "옹다물리다", "1", "다물다", "피동", ""))
        self.assertFalse(index.edges())
        for number, kind in [("3", "피동"), ("4", "사동")]:
            index.links.add(("20", number, "옹다물리다", "1", "옹다물다", kind, ""))
        self.assertEqual(set(index.edges()), {
            ("옹다물다", "VV", "옹다물리다", "피동", "1", "3", "ㄹ"),
            ("옹다물다", "VV", "옹다물리다", "사동", "1", "4", "ㄹ"),
        })

    def test_reu_compound_needs_both_alternations_and_matching_voice(self):
        for stem, changed, ending in [("꺼두", "꺼둘", "러"), ("뒤바", "뒤발", "라")]:
            forms = (stem + "르니", changed + ending)
            self.assertEqual(reu_target(stem + "르다", forms), changed + "리다")
            for form in forms:
                self.assertIsNone(reu_target(stem + "르다", (form,)))
        self.assertIsNone(reu_target("따르다", ("따르니", "따라")))
        self.assertIsNone(reu_target("꺼둘다", ("꺼두니",)))
        root = ("두르다", "VV", "둘리다", "피동", "1", "2", "르")
        compound = ("꺼두르다", "VV", "꺼둘리다", "피동", "3", "4", "르")
        self.assertEqual(list(compound_relations({root, compound})), [compound])
        self.assertFalse(list(compound_relations({compound})))
        index = VoiceIndex(True)
        index.bases["3"] = ("30", "꺼두르다", "VV", ("꺼둘리다",), "르", "휘두르다.")
        # 형태가 같아도 사동 지시로 피동 관계를 만들 수 없다.
        index.links.add(("40", "4", "꺼둘리다", "3", "꺼두르다", "사동", "휘두르게 하다."))
        self.assertFalse(list(compound_relations({root, *index.edges()})))

    def test_reu_causative_requires_both_causative_links(self):
        index = VoiceIndex(True)
        index.bases["3"] = ("30", "설마르다", "VV", ("설말리다",), "르", "덜 마르다.")
        index.links.add(("40", "4", "설말리다", "3", "설마르다", "사동", "덜 말리다."))
        root = ("마르다", "VV", "말리다", "사동", "1", "2", "르")
        expected = ("설마르다", "VV", "설말리다", "사동", "3", "4", "르")
        self.assertEqual(list(compound_relations({root, *index.edges()})), [expected])
        self.assertFalse(list(compound_relations({root})))

    def test_compound_needs_its_own_link_and_the_same_root_alternation(self):
        forms = ("엇눕는", "엇누워", "엇누우니")
        self.assertEqual(bieup_targets("엇눕다", forms, "VV"), ("엇눕히다", "엇누이다"))
        for i in range(3):
            self.assertFalse(bieup_targets("엇눕다", forms[:i] + forms[i+1:], "VV"))
        self.assertFalse(bieup_targets("굽다", ("굽는", "굽어", "굽으니"), "VV"))
        root = ("눕다", "VV", "눕히다", "사동", "1", "2", "ㅂ")
        compound = ("엇눕다", "VV", "엇눕히다", "사동", "3", "4", "ㅂ")
        other = ("엇눕다", "VV", "엇누이다", "사동", "3", "5", "ㅂ")
        self.assertEqual(set(compound_relations({root, compound, other})), {compound})
        self.assertFalse(list(compound_relations({root})))
        self.assertFalse(list(compound_relations({compound})))

    def test_regular_compound_requires_same_direction_and_pattern(self):
        for stem, ending in [
            ("둘러막", "아"), ("곱씹", "어"), ("내앉", "아"), ("여닫", "아"),
            ("되읽", "어"), ("뒤밟", "아"), ("들이꽂", "아"),
        ]:
            forms = [stem + suffix for suffix in ("는", "으니", ending)]
            expected = ("히다", "기다", "이다") if stem in ("여닫", "들이꽂") else ("히다", "이다")
            if stem == "들이꽂":
                expected += ("추다",)
            self.assertEqual(regular_targets(stem + "다", forms), tuple(stem + s for s in expected))
            for i in range(3):
                self.assertEqual(regular_targets(stem + "다", forms[:i] + forms[i+1:]), ())
        self.assertEqual(regular_targets("설잡다", ("설잡는", "설잡으니", "설잡어")), ())
        self.assertEqual(regular_targets("눕다", ("눕는", "누우니", "누워")), ())
        self.assertEqual(regular_targets("되묻다", ("되묻는", "되물으니", "되물어")), ())
        self.assertEqual(regular_targets("덧놓다", ("덧놓는", "덧놓으니", "덧놓아")), ("덧놓이다",))
        self.assertEqual(regular_targets("쌓다", ("쌓는", "쌓으니", "쌓아")), ("쌓이다",))
        self.assertEqual(regular_targets("싸다", ("싸는", "싸니", "싸")), ())
        root = ("잡다", "VV", "잡히다", "피동", "1", "2", "규칙")
        compound = ("설잡다", "VV", "설잡히다", "피동", "3", "4", "규칙")
        self.assertEqual(list(compound_relations({root, compound})), [compound])
        for i, value in [(2, "헛잡히다"), (2, "설잡이다"), (3, "사동"), (6, "ㅂ")]:
            wrong = list(compound)
            wrong[i] = value
            self.assertFalse(list(compound_relations({root, tuple(wrong)})))

    def test_regular_gi_requires_the_unchanged_stem_and_vowel(self):
        for stem, ending in [
            ("안", "아"), ("헐뜯", "어"), ("데삶", "아"), ("되감", "아"),
            ("헐벗", "어"), ("짓찢", "어"), ("되쫓", "아"), ("떠맡", "아"),
        ]:
            forms = [stem + suffix for suffix in ("는", "으니", ending)]
            self.assertIn(stem + "기다", regular_targets(stem + "다", forms))
            for i in range(3):
                self.assertEqual(regular_targets(stem + "다", forms[:i] + forms[i+1:]), ())
        self.assertEqual(regular_targets("되쫓다", ("되쫓는", "되쫓으니", "되쫓어")), ())
        self.assertNotIn("찍기다", regular_targets("찍다", ("찍는", "찍으니", "찍어")))

    def test_regular_single_stem_hi_causatives_require_both_sense_links(self):
        root = ("늙다", "VV", "늙히다", "사동", "337413", "221", "규칙")
        other = ("젖다", "VV", "젖히다", "사동", "544539", "53086", "규칙")
        standard = {root: (("410518", "410683"), False), other: (("289213", "294267"), False)}
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "pairs.tsv"
            write_voice_senses(path, standard, standard, [])
            self.assertEqual([row.split("\t")[0] for row in path.read_text().splitlines()[1:]],
                             ["늙다", "젖다"])
            # 한 판본에서 방향 또는 원뜻이 달라지면 단독 사동을 생성할 수 없다.
            for i, value in [(3, "피동"), (4, "334037"), (5, "37558")]:
                changed = list(root)
                changed[i] = value
                write_voice_senses(path, standard, {tuple(changed): standard[root]}, [])
                self.assertEqual(len(path.read_text().splitlines()), 1)

    def test_repeated_gloss_in_both_sources_requires_review(self):
        root = ("먹다", "VV", "먹히다", "피동", "1", "2", "규칙")
        compound = ("치먹다", "VV", "치먹히다", "피동", "3", "4", "규칙")
        index = VoiceIndex(True)
        index.bases["3"] = ("30", "치먹다", "VV", ("치먹히다",), "규칙", "물건이 팔리다.")
        index.links.add(("40", "4", "치먹히다", "3", "치먹다", "피동", "물건이  팔리다."))
        standard = index.edges()
        standard[root] = (("10", "20"), False)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "pairs.tsv"
            write_voice_senses(path, standard, standard, [])
            self.assertEqual(len(path.read_text().splitlines()), 1)
            opened = {**standard, compound: (("3", "4"), False)}
            write_voice_senses(path, standard, opened, [])
            self.assertEqual(len(path.read_text().splitlines()), 2)

    def test_adjective_requires_both_forms_and_causative_reference(self):
        forms = ("노여워", "노여우니")
        targets = bieup_targets("노엽다", forms, "VA")
        self.assertEqual(targets, ("노엽히다",))
        for form in forms:
            self.assertFalse(bieup_targets("노엽다", (form,), "VA"))
        self.assertFalse(bieup_targets("좁다", ("좁아", "좁으니"), "VA"))
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "노엽다", "VA", targets, "ㅂ", "분하다.")
        index.links = {("20", "2", "노엽히다", "1", "노엽다", kind, "") for kind in ("피동", "사동")}
        self.assertEqual(index.edges(), {("노엽다", "VA", "노엽히다", "사동", "1", "2", "ㅂ"): (("10", "20"), False)})

    def test_stem_requires_both_alternants(self):
        for stem, changed in [("걷", "걸"), ("되묻", "되물")]:
            forms = [stem + "는", changed + "어", changed + "으니"]
            self.assertEqual(alternating_target(stem + "다", forms), changed + "리다")
            for i in range(len(forms)):
                self.assertIsNone(alternating_target(stem + "다", forms[:i] + forms[i+1:]))
        self.assertIsNone(alternating_target("묻다", ("묻는", "묻어", "묻으니")))

    def test_link_needs_whole_lemma_and_sense(self):
        def observe(index, number, lemma, definition, forms=()):
            conjugations = "".join(
                f"<conjugation_info><conjugation>{f}</conjugation></conjugation_info>"
                for f in forms
            )
            item = ET.fromstring(f"""<item><target_code>{number}0</target_code>
                <word_info><word_unit>단어</word_unit><word>{lemma}</word>
                <conju_info>{conjugations}</conju_info><pos_info><pos>동사</pos>
                <sense_info><sense_code>{number}</sense_code><type>일반어</type>
                <definition>시험</definition>
                <definition_original><![CDATA[{definition}]]></definition_original>
                </sense_info></pos_info></word_info></item>""")
            index.observe(item, stdict_record(item))

        # ㅁ이 두 모음 앞에서 유지돼도 피동 지시가 있어야 하며 합성어에 상속하지 않는다.
        for lemma, forms, kind, accepted in [
            ("심다", ("심어", "심으니"), "피동", True),
            ("품다", ("품어", "품으니"), "피동", True),
            ("품다", ("품어",), "피동", False),
            ("품다", ("품으니",), "피동", False),
            ("품다", ("품어", "품으니"), "사동", False),
            ("되감다", ("되감아", "되감으니"), "피동", False),
        ]:
            index = VoiceIndex(True)
            observe(index, "1", lemma, "동작", forms)
            target = lemma[:-1] + "기다"
            observe(index, "2", target, f"‘<sense_no>1</sense_no>{lemma}’의 {kind}사.")
            expected = {(lemma, "VV", target, kind, "1", "2", "ㅁ")} if accepted else set()
            self.assertEqual(set(index.edges()), expected)

        # ㅟ 활용을 확인해도 본말만 가리키는 정의에서 파생 방향을 추론하지 않는다.
        index = VoiceIndex(True)
        observe(index, "1", "섞바꾸다", "차례를 바꾸다.", ("섞바꾸어", "섞바꿔", "섞바꾸니"))
        for number, definition in [
            ("2", "‘<sense_no>1</sense_no>섞바꾸다’의 피동사."),
            ("3", "‘<sense_no>4</sense_no>섞바꾸이다’의 준말."),
            ("5", "‘<sense_no>1</sense_no>바꾸다’의 피동사."),
        ]:
            observe(index, number, "섞바뀌다", definition, ("섞바뀌어", "섞바뀌니"))
        self.assertEqual(index.bases["2"][4], "ㅟ")
        self.assertEqual(set(index.edges()), {("섞바꾸다", "VV", "섞바뀌다", "피동", "1", "2", "ㅜ")})

        index = VoiceIndex(True)
        observe(index, "1", "헛듣다", "잘못 듣다.", ("헛듣는", "헛들어", "헛들으니"))
        for number, base, word in [("2", "1", "헛듣다"), ("3", "1", "듣다"), ("4", "5", "헛듣다")]:
            observe(index, number, "헛들리다", f"‘<sense_no>{base}</sense_no>{word}’의 피동사.",
                    ("헛들리어", "헛들려", "헛들리니"))
        # ㅣ 어간 원형으로 색인한 항목의 기존 ㄷ 피동 근거도 보존한다.
        self.assertEqual(index.bases["2"][4], "ㅣ")
        edges = index.edges()
        key = ("헛듣다", "VV", "헛들리다", "피동", "1", "2", "ㄷ")
        self.assertEqual(edges, {key: (("10", "20"), False)})
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "voice-senses.tsv"
            for field, value in [(3, "사동"), (4, "5"), (5, "6")]:
                other = list(key)
                other[field] = value
                write_voice_senses(path, edges, {tuple(other): (("1", "2"), False)}, [])
                self.assertEqual(len(path.read_text().splitlines()), 1)
            write_voice_senses(path, edges, {key: (("1", "2"), False)}, [])
            self.assertEqual(len(path.read_text().splitlines()), 2)

        for stem, ending in [("설맞", "아"), ("설익", "어")]:
            index = VoiceIndex(True)
            forms = tuple(stem + e for e in ("는", ending, "으니"))
            observe(index, "1", stem + "다", "원뜻", forms)
            # 같은 표기의 다른 단어는 참조한 단어와 구분한다.
            observe(index, "3", stem + "다", "다른 뜻", forms)
            observe(index, "2", stem + "히다", f"‘<word_no>10</word_no>{stem}다’의 사동사.",
                    tuple(stem + e for e in ("히어", "혀", "히니")))
            key = (stem + "다", "VV", stem + "히다", "사동", "1", "2", "규칙")
            self.assertFalse(index.edges())
            self.assertEqual(index.edges([key]), {key: (("10", "20"), False)})
            # 표기, 방향, 원뜻의 단어 소속 또는 결과 뜻 번호가 다르면 연결하지 않는다.
            for field, value in [(0, "익다"), (2, "익히다"), (3, "피동"), (4, "3"), (5, "4")]:
                other = list(key)
                other[field] = value
                self.assertFalse(index.edges([tuple(other)]))
