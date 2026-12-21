from __future__ import annotations

import tempfile
import unittest
import zipfile
import xml.etree.ElementTree as ET
from dataclasses import replace
from pathlib import Path
from unittest.mock import patch

from nikl_import import (
    KrDictEntry,
    PredicateRecord,
    recover_adverb_links,
    adverb_headwords,
    adverbial_i_candidates,
    import_snapshot,
    krdict_record,
    krdict_related_adverbs,
    krdict_related_voice_derivations,
    normalize_headword,
    opendict_record,
    stdict_record,
    stdict_related_nominals,
)
from nikl_endings import ending_categories, krdict_endings, normalize_ending, stdict_endings
from nikl_particles import (
    generated_surfaces,
    grammar_hosts,
    krdict_particles,
    normalize_particle,
    opendict_particles,
    stdict_particles,
)


class NiklImportTest(unittest.TestCase):
    def test_normalizes_hyphens_and_preserves_homonym_suffix(self) -> None:
        self.assertEqual(normalize_headword("다르다01"), ("다르다", "01"))
        self.assertEqual(normalize_headword("푸르-다"), ("푸르다", ""))

    def test_related_nominal_needs_headword_segmentation_and_direct_nominal_origin(self) -> None:
        for headword, origin, pos, expected in [
            ("얼-음01", "＜어름＜훈해＞←얼-+-음", "명사", [("얼다", "얼음", "123")]),
            ("울-음", "＜우룸＜석상＞←울-+-움", "명사", [("울다", "울음", "123")]),
            ("얼음02", "", "명사", []),
            ("살-얼음", "←살-+얼-+-음", "명사", []),
            ("울음-소리", "←울-+-움+-ㅅ+소리", "명사", []),
            ("얼-음", "←얼-+-음", "부사", []),
        ]:
            with self.subTest(headword=headword, origin=origin, pos=pos):
                item = ET.fromstring(f"""<item><word_info>
                    <word>{headword}</word><origin>{origin}</origin>
                    <pos_info><pos_code>123</pos_code><pos>{pos}</pos>
                    <sense_info><type>일반어</type></sense_info></pos_info>
                    </word_info></item>""")
                self.assertEqual(list(stdict_related_nominals(item)), expected)

    def test_imports_krdict_conjugations_by_source_record(self) -> None:
        source = b"""<?xml version="1.0" encoding="UTF-8"?>
<LexicalResource><Lexicon><LexicalEntry val="26824">
  <feat att="homonym_number" val="0"/>
  <feat att="partOfSpeech" val="\xed\x98\x95\xec\x9a\xa9\xec\x82\xac"/>
  <Lemma><feat att="writtenForm" val="\xeb\x8b\xa4\xeb\xa5\xb4\xeb\x8b\xa4"/></Lemma>
  <WordForm><feat att="type" val="\xed\x99\x9c\xec\x9a\xa9"/><feat att="writtenForm" val="\xeb\x8b\xac\xeb\x9d\xbc"/></WordForm>
</LexicalEntry></Lexicon></LexicalResource>"""
        records, stats = self.import_fixture("krdict", "LexicalEntry", krdict_record, source)

        self.assertEqual(len(records), 1)
        self.assertEqual(records[0].source_id, "26824")
        self.assertEqual(records[0].lemma, "다르다")
        self.assertEqual(records[0].pos, "VA")
        self.assertEqual(records[0].conjugations, ("달라",))
        self.assertEqual(stats.item_count, 1)

    def test_imports_stdict_pos_and_marks_redirects(self) -> None:
        source = """<?xml version="1.0" encoding="UTF-8"?>
<channel><item><target_code>72197</target_code><word_info>
  <word>다르다02</word>
  <pos_info><pos_code>72197001</pos_code><pos>동사</pos>
    <comm_pattern_info><sense_info><type>일반어</type><definition>→ 다루다.</definition></sense_info></comm_pattern_info>
  </pos_info>
</word_info></item></channel>""".encode()
        records, _ = self.import_fixture("stdict", "item", stdict_record, source)

        self.assertEqual(len(records), 1)
        self.assertEqual(records[0].source_id, "72197:72197001")
        self.assertEqual(records[0].raw_homonym, "02")
        self.assertEqual(records[0].lexical_status, "redirect")

    def test_imports_opendict_status_without_promoting_it(self) -> None:
        source = """<?xml version="1.0" encoding="UTF-8"?>
<channel><item><target_code>1</target_code>
  <wordInfo><word>푸르다001</word><conju_info><conjugation_info><conjugation>푸르러</conjugation></conjugation_info></conju_info></wordInfo>
  <senseInfo><pos>형용사</pos><type>방언</type><definition>합성 fixture</definition></senseInfo>
</item></channel>""".encode()
        records, _ = self.import_fixture("opendict", "item", opendict_record, source)

        self.assertEqual(len(records), 1)
        self.assertEqual(records[0].lemma, "푸르다")
        self.assertEqual(records[0].lexical_status, "방언")
        self.assertEqual(records[0].conjugations, ("푸르러",))

    def test_rejects_unexpected_invalid_xml_byte_count(self) -> None:
        source = b"<LexicalResource>\x08</LexicalResource>"
        with self.assertRaisesRegex(ValueError, "expected 0 invalid XML bytes, found 1"):
            self.import_fixture("krdict", "LexicalEntry", krdict_record, source)

    def test_records_allowlisted_invalid_xml_byte_location(self) -> None:
        source = b"<LexicalResource>\x08</LexicalResource>"
        _, stats = self.import_fixture(
            "krdict",
            "LexicalEntry",
            krdict_record,
            source,
            expected_invalid_bytes=1,
        )

        self.assertEqual(stats.sanitized_byte_count, 1)
        self.assertEqual(stats.sanitized_locations, ("fixture.xml:17",))

    def test_reuses_sha_keyed_extracted_snapshot(self) -> None:
        source = b"<LexicalResource><Lexicon/></LexicalResource>"
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / "fixture.zip"
            cache = root / "cache"
            with zipfile.ZipFile(path, "w") as archive:
                archive.writestr("fixture.xml", source)
            first, _ = import_snapshot(
                "krdict",
                path,
                "LexicalEntry",
                krdict_record,
                cache_directory=cache,
            )
            with patch("nikl_import.extract_snapshot", side_effect=AssertionError("cache miss")):
                second, _ = import_snapshot(
                    "krdict",
                    path,
                    "LexicalEntry",
                    krdict_record,
                    cache_directory=cache,
                )

            self.assertEqual(first, second)
            self.assertEqual(len(list(cache.glob("krdict/*/.complete"))), 1)

    def test_accepts_only_bidirectional_predicate_adverb_relations(self) -> None:
        entries = {
            "1": KrDictEntry(
                "상관없다",
                "형용사",
                (("파생어", "2", "상관없이"), ("파생어", "3", "일방향으로")),
            ),
            "2": KrDictEntry(
                "상관없이",
                "부사",
                (("☞(가 보라)", "1", "상관없다"),),
            ),
            "3": KrDictEntry("일방향으로", "부사", ()),
        }

        self.assertEqual(krdict_related_adverbs(entries), {"1": ("상관없이",)})

    def test_subentry_without_krdict_relation_requires_matching_inflections(self) -> None:
        base = PredicateRecord("krdict", "1", "", "가엽다", "VA", "일반어",
                               ("가여워", "가여우니"), (), (), ())
        standard = replace(base, source="stdict", source_id="2:1",
                           adverb_links=(("가여이", "3"),),
                           attested_adverbials=(("가여이", "3:1"),))
        opened = replace(base, source="opendict", source_id="4:1",
                         attested_adverbials=(("가여이", "5:1"),))
        records = [base, standard, opened]
        self.assertEqual(recover_adverb_links(records), 1)
        self.assertEqual(records[0].related_adverbs, ("가여이",))
        # 직접 참조와 충돌하거나 두 활용 계열 중 하나가 빠진 경우는 보류한다.
        for records in [
            [replace(base, adverb_links=(("가여이", "6"),)), standard, opened],
            [replace(base, adverb_links=(("가엾이", ""),)), standard, opened],
            [base, replace(standard, conjugations=("가여우니",)), opened],
            [base, standard, replace(opened, conjugations=("가여워",))],
            [base, replace(standard, adverb_links=()), opened],
        ]:
            self.assertEqual(recover_adverb_links(records), 0)

    def test_missing_adverb_ids_need_independent_subentry_evidence(self) -> None:
        base = PredicateRecord("krdict", "1", "", "향기롭다", "VA", "일반어",
                               ("향기로워",), (), (), (), adverb_links=(("향기로이", ""),))
        standard = replace(base, source="stdict", source_id="2:1",
                           adverb_links=(("향기로이", "3"),),
                           attested_adverbials=(("향기로이", "3:1"),))
        opened = replace(base, source="opendict", source_id="4:1", adverb_links=(),
                         attested_adverbials=(("향기로이", "5:1"),))
        for missing in ("", "0"):
            entry = replace(base, adverb_links=(("향기로이", missing),))
            records = [entry, standard, opened]
            self.assertEqual(recover_adverb_links(records), 1)
            self.assertEqual(records[0].related_adverbs, ("향기로이",))
        # 연결 번호·활용·품사·표기·독립 사전 중 하나라도 어긋나면 복원하지 않는다.
        for records in [
            [base, standard],
            [base, replace(standard, adverb_links=(("향기로이", "9"),)), opened],
            [base, replace(standard, adverb_links=(("향기롭게", "3"),)), opened],
            [base, standard, replace(opened, lexical_status="옛말")],
            [replace(base, conjugations=("향기롭고",)), standard, opened],
            [replace(base, pos="VV"), standard, opened],
            [replace(base, adverb_links=(("향기로이", "7"),)), standard, opened],
        ]:
            self.assertEqual(recover_adverb_links(records), 0)
            self.assertFalse(records[0].related_adverbs)

    def test_accepts_only_bidirectional_bounded_voice_relations(self) -> None:
        entries = {
            "1": KrDictEntry(
                "밀다",
                "동사",
                (("파생어", "2", "밀리다"), ("파생어", "3", "밀어내다")),
            ),
            "2": KrDictEntry("밀리다", "동사", (("☞(가 보라)", "1", "밀다"),)),
            "3": KrDictEntry("밀어내다", "동사", (("☞(가 보라)", "1", "밀다"),)),
        }

        self.assertEqual(krdict_related_voice_derivations(entries), {"1": (("밀리다", "2"),)})

    def test_voice_requires_direct_links_even_with_stem_changes(self) -> None:
        for base, pos, target in [
            ("높다", "형용사", "높이다"), ("낮다", "형용사", "낮추다"),
            ("잠자다", "동사", "잠재우다"), ("흐르다", "동사", "흘리다"),
            ("싣다", "동사", "실리다"),
            ("끝나다", "동사", "끝내다"), ("걷어차다", "동사", "걷어채다"),
            ("놀라다", "동사", "놀래다"), ("까다", "동사", "깨다"),
        ]:
            entries = {
                "1": KrDictEntry(base, pos, (("파생어", "2", target),)),
                "2": KrDictEntry(target, "동사", ()),
            }
            self.assertEqual(krdict_related_voice_derivations(entries), {})
            entries["2"] = KrDictEntry(target, "동사", (("☞(가 보라)", "1", base),))
            self.assertEqual(krdict_related_voice_derivations(entries), {"1": ((target, "2"),)})

    def test_compound_voice_requires_the_whole_lemma_pair(self) -> None:
        entries = {
            "1": KrDictEntry("나다", "동사", (("파생어", "2", "내다"),)),
            "2": KrDictEntry("내다", "동사", (("☞(가 보라)", "1", "나다"),)),
            "3": KrDictEntry("빛나다", "동사", ()),
            "4": KrDictEntry("빛내다", "동사", (("☞(가 보라)", "3", "빛나다"),)),
        }
        # 후행 어근만 연결되거나 앞부분, 받침, 초성이 달라지는 대조군은 제외한다.
        for a, b in [("빛나다", "끝내다"), ("살다", "샐다"), ("차다", "깨다")]:
            entries["5"] = KrDictEntry(a, "동사", (("파생어", "6", b),))
            entries["6"] = KrDictEntry(b, "동사", (("☞(가 보라)", "5", a),))
            self.assertEqual(krdict_related_voice_derivations(entries), {"1": (("내다", "2"),)})

    def test_reviewed_voice_stems_require_both_identifiers_and_links(self) -> None:
        entries = {
            "14835": KrDictEntry("가두다", "동사", (("파생어", "15404", "갇히다"),)),
            "15404": KrDictEntry("갇히다", "동사", ()),
        }
        self.assertEqual(krdict_related_voice_derivations(entries), {})
        entries["15404"] = KrDictEntry("갇히다", "동사", (("☞(가 보라)", "14835", "가두다"),))
        self.assertEqual(krdict_related_voice_derivations(entries), {"14835": (("갇히다", "15404"),)})
        # 같은 표기라도 검토한 동형어의 ID가 다르면 교체를 적용하지 않는다.
        entries["1"] = entries.pop("14835")
        entries["15404"] = KrDictEntry("갇히다", "동사", (("☞(가 보라)", "1", "가두다"),))
        self.assertEqual(krdict_related_voice_derivations(entries), {})

    def test_generates_bounded_adverbial_i_candidates(self) -> None:
        self.assertEqual(adverbial_i_candidates("같다"), ("같이",))
        self.assertEqual(adverbial_i_candidates("없다"), ("없이",))
        self.assertEqual(adverbial_i_candidates("다르다"), ("달리",))
        self.assertEqual(adverbial_i_candidates("가볍다", ("가벼워",)), ("가벼이",))
        self.assertEqual(adverbial_i_candidates("곱다", ("고와",)), ("고이",))
        self.assertEqual(adverbial_i_candidates("곱다", ("곱아",)), ())
        self.assertEqual(adverbial_i_candidates("깊다"), ())
        self.assertEqual(adverbial_i_candidates("명사"), ())

    def test_extracts_only_general_adverb_headwords(self) -> None:
        krdict = ET.fromstring(
            """<LexicalEntry val="2"><feat att="partOfSpeech" val="부사"/>
            <Lemma><feat att="writtenForm" val="같이"/></Lemma></LexicalEntry>"""
        )
        stdict = ET.fromstring(
            """<item><target_code>3</target_code><word_info><word>달리01</word>
            <pos_info><pos_code>4</pos_code><pos>부사</pos><comm_pattern_info>
            <sense_info><type>일반어</type><definition>내용</definition></sense_info>
            </comm_pattern_info></pos_info></word_info></item>"""
        )

        self.assertEqual(adverb_headwords("krdict", krdict, {"같이"}), (("같이", "2"),))
        self.assertEqual(
            adverb_headwords("stdict", stdict, {"달리"}),
            (("달리", "3:4"),),
        )

    def test_extracts_and_classifies_ending_headwords(self) -> None:
        krdict = ET.fromstring(
            """<LexicalEntry val="1"><feat att="partOfSpeech" val="어미"/>
            <Lemma><feat att="writtenForm" val="-더니"/></Lemma>
            <Sense><feat att="definition" val="회상을 나타내는 연결 어미."/></Sense>
            </LexicalEntry>"""
        )
        stdict = ET.fromstring(
            """<item><target_code>2</target_code><word_info><word>-더니</word>
            <pos_info><pos_code>3</pos_code><pos>어미</pos><comm_pattern_info>
            <sense_info><definition>회상을 나타내는 연결 어미.</definition></sense_info>
            </comm_pattern_info></pos_info></word_info></item>"""
        )

        self.assertEqual(normalize_ending(" -으시- "), ("-으시-", "으시"))
        self.assertEqual(ending_categories(["명사형 전성 어미."]), ("nominalizer",))
        self.assertEqual(krdict_endings(krdict)[0].surface, "더니")
        self.assertEqual(stdict_endings(stdict)[0].source_id, "2:3")

    def test_extracts_particle_headwords_without_definition_text(self) -> None:
        krdict = ET.fromstring(
            """<LexicalEntry val="1"><feat att="partOfSpeech" val="조사"/>
            <Lemma><feat att="writtenForm" val="까지"/></Lemma>
            <Sense><feat att="annotation" val="체언이나 부사어 뒤에 붙는다."/></Sense>
            </LexicalEntry>"""
        )
        stdict = ET.fromstring(
            """<item><target_code>2</target_code><word_info><word>도07</word>
            <pos_info><pos_code>3</pos_code><pos>조사</pos><comm_pattern_info>
            <sense_info><type>일반어</type><sense_grammar_info>
            <grammar>체언이나 부사어 뒤에 붙는다.</grammar></sense_grammar_info>
            <definition>복사하지 않을 내용</definition></sense_info>
            </comm_pattern_info></pos_info></word_info></item>"""
        )
        opendict = ET.fromstring(
            """<item><target_code>4</target_code><wordInfo><word>까지</word></wordInfo>
            <senseInfo><pos>조사</pos><type>일반어</type></senseInfo></item>"""
        )

        self.assertEqual(normalize_particle(" -까지01 "), ("-까지01", "까지"))
        self.assertEqual(krdict_particles(krdict)[0].surface, "까지")
        self.assertEqual(krdict_particles(krdict)[0].hosts, ("adverb", "nominal"))
        self.assertEqual(stdict_particles(stdict)[0].source_id, "2:3")
        self.assertEqual(stdict_particles(stdict)[0].statuses, ("일반어",))
        self.assertEqual(stdict_particles(stdict)[0].hosts, ("adverb", "nominal"))
        self.assertEqual(opendict_particles(opendict)[0].source_id, "4:1")
        self.assertEqual(
            grammar_hosts(["받침 없는 체언이나 연결 어미 뒤에 붙는다."]),
            ("nominal", "predicate-ending"),
        )

    def test_generates_particle_catalog_surfaces_from_bounded_transitions(self) -> None:
        generated = generated_surfaces(
            {
                "까지": ["particle.limit"],
                "도": ["particle.additive"],
                "만": ["particle.only"],
            },
            {
                "particle.limit": ["particle.additive", "particle.only"],
                "particle.additive": [],
                "particle.only": [],
            },
            max_rules=2,
        )

        self.assertIn("까지도", generated)
        self.assertIn("까지만", generated)
        self.assertNotIn("도까지", generated)

    def import_fixture(
        self,
        source_name: str,
        tag: str,
        adapter,
        source: bytes,
        expected_invalid_bytes: int = 0,
    ):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "fixture.zip"
            with zipfile.ZipFile(path, "w") as archive:
                archive.writestr("fixture.xml", source)
            return import_snapshot(
                source_name,
                path,
                tag,
                adapter,
                expected_invalid_bytes,
            )


if __name__ == "__main__":
    unittest.main()
