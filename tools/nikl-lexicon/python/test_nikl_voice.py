import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

from nikl_import import stdict_record
from nikl_voice import VoiceIndex, alternating_target, write_voice_senses


class VoiceTests(unittest.TestCase):
    def test_compound_needs_its_own_link_and_the_same_root_alternation(self):
        from nikl_voice import compound_causatives, bieup_targets
        forms = ("엇눕는", "엇누워", "엇누우니")
        self.assertEqual(bieup_targets("엇눕다", forms, "VV"), ("엇눕히다", "엇누이다"))
        for i in range(3):
            self.assertFalse(bieup_targets("엇눕다", forms[:i] + forms[i+1:], "VV"))
        self.assertFalse(bieup_targets("굽다", ("굽는", "굽어", "굽으니"), "VV"))
        root = ("눕다", "VV", "눕히다", "사동", "1", "2")
        compound = ("엇눕다", "VV", "엇눕히다", "사동", "3", "4")
        other = ("엇눕다", "VV", "엇누이다", "사동", "3", "5")
        self.assertEqual(set(compound_causatives({root, compound, other})), {compound})
        self.assertFalse(list(compound_causatives({root})))
        self.assertFalse(list(compound_causatives({compound})))

    def test_adjective_requires_both_forms_and_causative_reference(self):
        from nikl_voice import bieup_targets
        forms = ("노여워", "노여우니")
        targets = bieup_targets("노엽다", forms, "VA")
        self.assertEqual(targets, ("노엽히다",))
        for form in forms:
            self.assertFalse(bieup_targets("노엽다", (form,), "VA"))
        self.assertFalse(bieup_targets("좁다", ("좁아", "좁으니"), "VA"))
        index = VoiceIndex(True)
        index.bases["1"] = ("10", "노엽다", "VA", targets)
        index.links = {("20", "2", "노엽히다", "1", "노엽다", kind) for kind in ("피동", "사동")}
        self.assertEqual(index.edges(), {("노엽다", "VA", "노엽히다", "사동", "1", "2"): ("10", "20")})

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

        index = VoiceIndex(True)
        observe(index, "1", "헛듣다", "잘못 듣다.", ("헛듣는", "헛들어", "헛들으니"))
        for number, base, word in [("2", "1", "헛듣다"), ("3", "1", "듣다"), ("4", "5", "헛듣다")]:
            observe(index, number, "헛들리다", f"‘<sense_no>{base}</sense_no>{word}’의 피동사.")
        edges = index.edges()
        key = ("헛듣다", "VV", "헛들리다", "피동", "1", "2")
        self.assertEqual(edges, {key: ("10", "20")})
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "voice-senses.tsv"
            for field, value in [(3, "사동"), (4, "5"), (5, "6")]:
                other = list(key)
                other[field] = value
                write_voice_senses(path, edges, {tuple(other): ("1", "2")}, [])
                self.assertEqual(len(path.read_text().splitlines()), 1)
            write_voice_senses(path, edges, {key: ("1", "2")}, [])
            self.assertEqual(len(path.read_text().splitlines()), 2)
