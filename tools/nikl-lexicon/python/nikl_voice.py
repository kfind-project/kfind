"""일반어 용언의 뜻 번호로 두 사전의 직접 피·사동 관계를 대조한다."""
import csv
import re

from nikl_import import SUPPORTED_POS, normalize_headword

REFERENCE = re.compile(r"‘<sense_no>([0-9]+)</sense_no>([가-힣-]+)’의 (피동|사동)사\.$")


def senses(item, standard):
    word = item.find("word_info" if standard else "wordInfo")
    if word is None or word.findtext("word_unit") != ("단어" if standard else "어휘"):
        return
    lemma, _ = normalize_headword(word.findtext("word", ""))
    if not lemma.endswith("다"):
        return
    identifier = item.findtext("target_code")
    for group in word.findall("pos_info") if standard else item.findall("senseInfo"):
        pos = SUPPORTED_POS.get(group.findtext("pos"))
        if not pos:
            continue
        for sense in group.findall(".//sense_info") if standard else [group]:
            if sense.findtext("type") != "일반어":
                continue
            number = sense.findtext("sense_code") if standard else identifier
            original = sense.findtext("definition_original", "").strip()
            if number and not original.startswith("→"):
                yield number, identifier, lemma, pos, original


def alternating_target(lemma, forms):
    stem = lemma[:-1]
    if not stem or not "가" <= stem[-1] <= "힣" or (ord(stem[-1]) - ord("가")) % 28 != 7:
        return None
    changed = stem[:-1] + chr(ord(stem[-1]) + 1)
    if (stem + "는" in forms and changed + "으니" in forms
            and any(changed + ending in forms for ending in "아어")):
        return changed + "리다"
    return None


class VoiceIndex:
    def __init__(self, standard):
        self.standard = standard
        self.bases = {}
        self.links = set()

    def observe(self, item, records):
        for record in records:
            if record.pos != "VV" or record.lexical_status != "일반어":
                continue
            target = alternating_target(record.lemma, record.conjugations)
            if not target and not record.lemma.endswith("리다"):
                continue
            for number, identifier, lemma, pos, original in senses(item, self.standard):
                if pos != "VV" or lemma != record.lemma:
                    continue
                if target:
                    entry = identifier, lemma, target
                    if self.bases.setdefault(number, entry) != entry:
                        raise ValueError(f"원뜻 번호 충돌 {number}")
                elif match := REFERENCE.search(original):
                    self.links.add((identifier, number, lemma, *match.groups()))

    def edges(self):
        edges = {}
        for target_id, result, target, base, written, kind in self.links:
            if base not in self.bases:
                continue
            source_id, lemma, expected = self.bases[base]
            if target == expected and normalize_headword(written)[0] == lemma:
                key = lemma, "VV", target, kind, base, result
                ids = source_id, target_id
                if edges.setdefault(key, ids) != ids:
                    raise ValueError(f"표제어 번호 충돌 {key}")
        return edges


def write_voice_senses(path, standard, opened, records):
    direct = {(r.lemma, r.pos, target) for r in records
              for target, _ in r.related_voice_derivations}
    with path.open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["원형", "품사", "결과", "표준원형", "표준결과", "우리말샘원뜻", "우리말샘결과뜻", "관계"])
        for key in sorted(standard.keys() & opened.keys()):
            if key[:3] not in direct:
                writer.writerow([*key[:3], *standard[key], *key[4:], key[3]])
