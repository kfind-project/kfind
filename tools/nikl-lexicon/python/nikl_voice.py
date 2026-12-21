"""일반어 용언의 뜻 번호로 두 사전의 직접 피·사동 관계를 대조한다."""
import csv
import re

from nikl_import import SUPPORTED_POS, normalize_headword

REFERENCE = re.compile(r"‘<sense_no>([0-9]+)</sense_no>([가-힣-]+(?:「[1-9][0-9]*」|_)?)’의 (피동|사동)사\.$")
MISSING_PARTICLE = re.compile(r"‘<sense_no>([0-9]+)</sense_no>([가-힣-]+)’(피동|사동)사\.$")
WORD_CAUSATIVE = re.compile(r"‘<word_no>([0-9]+)</word_no>([가-힣-]+)’의 사동사\.$")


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


def bieup_targets(lemma, forms, pos):
    if len(lemma) < 2 or not "가" <= lemma[-2] <= "힣" or (ord(lemma[-2]) - ord("가")) % 28 != 17:
        return ()
    stem = lemma[:-1]
    changed = stem[:-1] + chr(ord(stem[-1]) - 17)
    if changed + "워" not in forms or changed + "우니" not in forms:
        return ()
    if pos == "VA":
        return (stem + "히다",)
    if pos == "VV" and stem + "는" in forms:
        return stem + "히다", changed + "이다"
    return ()


def rieul_targets(lemma, forms, pos="VV"):
    if len(lemma) < 2 or not "가" <= lemma[-2] <= "힣":
        return ()
    syllable = ord(lemma[-2]) - ord("가")
    if syllable % 28 != 8:
        return ()
    reduced = lemma[:-2] + chr(ord(lemma[-2]) - 8)
    ending = "아" if syllable // 28 % 21 in (0, 2, 8, 9) else "어"
    if lemma[:-1] + ending in forms and reduced + "니" in forms and reduced + "오" in forms:
        if pos == "VA":
            return (lemma[:-1] + "리다",)
        return lemma[:-1] + "이다", lemma[:-1] + "리다"
    return ()


def regular_targets(lemma, forms, pos="VV"):
    if len(lemma) < 2 or not "가" <= lemma[-2] <= "힣":
        return ()
    syllable = ord(lemma[-2]) - ord("가")
    final = syllable % 28
    if not final or (pos == "VA" and final not in (1, 9, 11, 22, 26)):
        return ()
    stem = lemma[:-1]
    ending = "아" if syllable // 28 % 21 in (0, 2, 8) else "어"
    if stem + "으니" not in forms or stem + ending not in forms:
        return ()
    if pos == "VA":
        if final in (1, 26):
            return (stem + "이다",)
        return (stem + ("추다" if final == 22 else "히다"),)
    if stem + "는" not in forms:
        # 한 음절 ㅁ 어간이 두 모음 앞에서 유지되면 -기- 피동만 대조한다.
        if len(stem) == 1 and final == 16:
            return (stem + "기다",)
        return ()
    # 받침은 대조할 접미사만 정한다. 승인에는 양쪽 사전의 뜻별 지시가 필요하다.
    targets = []
    if final == 15:  # ㅀ은 ㄹ 탈락 없이 굻어·굻으니·굻는처럼 활용한다.
        targets.append(stem + "리다")
    if final in (1, 5, 7, 9, 11, 17, 22):
        targets.append(stem + "히다")
    if final in (4, 7, 10, 16, 19, 22, 23, 25):
        targets.append(stem + "기다")
    targets.append(stem + "이다")
    if final == 22:
        targets.append(stem + "추다")
    return tuple(targets)


def wi_targets(lemma, forms):
    stem = lemma[:-1]
    if not stem or not "가" <= stem[-1] <= "힣":
        return ()
    if (ord(stem[-1]) - ord("가")) % (21 * 28) != 16 * 28:
        return ()
    if stem + "어" in forms and stem + "니" in forms:
        return stem + "이다", stem + "우다"
    return ()


def contracted_i_targets(lemma, forms):
    stem = lemma[:-1]
    if not stem or not "가" <= stem[-1] <= "힣":
        return ()
    if (ord(stem[-1]) - ord("가")) % (21 * 28) != 20 * 28:
        return ()
    # 받침 없는 ㅣ에 어가 붙을 때 같은 초성의 ㅕ로 줄어드는지 대조한다.
    contracted = stem[:-1] + chr(ord(stem[-1]) - (20 - 6) * 28)
    if all(form in forms for form in (stem + "어", contracted, stem + "니")):
        return stem + "이다", stem + "우다"
    return ()


ROUND_CONTRACTIONS = {8 * 28: ("ㅗ", "아", 28), 11 * 28: ("ㅚ", "어", -28), 13 * 28: ("ㅜ", "어", 28)}


def contracted_ou_target(lemma, forms):
    stem = lemma[:-1]
    if not stem or not "가" <= stem[-1] <= "힣":
        return None
    vowel = (ord(stem[-1]) - ord("가")) % (21 * 28)
    contraction = ROUND_CONTRACTIONS.get(vowel)
    if not contraction:
        return None
    # ㅗ·ㅜ는 다음 중성인 ㅘ·ㅝ로, ㅚ는 앞 중성인 ㅙ로 줄어든다.
    pattern, ending, offset = contraction
    contracted = stem[:-1] + chr(ord(stem[-1]) + offset)
    if all(form in forms for form in (stem + ending, contracted, stem + "니")):
        targets = (stem + "이다",)
        if pattern == "ㅜ":
            # ㅜ와 -이-가 합쳐진 ㅟ도 결과 자체에 직접 지시가 있을 때만 연결한다.
            targets += (stem[:-1] + chr(ord(stem[-1]) + 3 * 28) + "다",)
        return pattern, targets
    return None


def contracted_ae_e_target(lemma, forms):
    stem = lemma[:-1]
    if not stem or not "가" <= stem[-1] <= "힣":
        return None
    # ㅐ·ㅔ 뒤의 -어가 줄면 마지막 음절은 어간과 같다.
    if (ord(stem[-1]) - ord("가")) % (21 * 28) not in (28, 5 * 28):
        return None
    if all(form in forms for form in (stem + "어", stem, stem + "니")):
        return stem + "이다"
    return None


def vowel_causative_target(lemma, forms):
    stem = lemma[:-1]
    if not stem or not "가" <= stem[-1] <= "힣" or stem + "니" not in forms:
        return None
    # 받침 없는 ㅏ·ㅓ·ㅡ에서 다음 중성인 ㅐ·ㅔ·ㅢ로 교체한다.
    offset = ord(stem[-1]) - ord("가")
    if offset % 28 or offset // 28 % 21 not in (0, 4, 18):
        return None
    if offset // 28 % 21 == 18:
        if not any(stem[:-1] + chr(ord(stem[-1]) - distance * 28) in forms for distance in (18, 14)):
            return None
    elif stem not in forms:
        return None
    return stem[:-1] + chr(ord(stem[-1]) + 28) + "우다"


def reu_target(lemma, forms):
    if len(lemma) < 3 or not lemma.endswith("르다") or not "가" <= lemma[-3] <= "힣":
        return None
    syllable = ord(lemma[-3]) - ord("가")
    if syllable % 28:
        return None
    changed = lemma[:-3] + chr(ord(lemma[-3]) + 8)
    ending = "라" if syllable // 28 % 21 in (0, 8) else "러"
    if lemma[:-1] + "니" in forms and changed + ending in forms:
        return changed + "리다"
    return None


def compound_relations(edges, vowel_roots=()):
    roots = {(a, b, kind, pattern) for a, pos, b, kind, _, _, pattern in edges
             if pos == "VV"}
    roots.update(vowel_roots)
    for key in edges:
        lemma, pos, target, kind, _, _, pattern = key
        if pos != "VV":
            continue
        # 르 앞 음절까지 교체에 참여하므로 두 음절 이상의 어근을 비교한다.
        starts = range(1, len(lemma) - 2) if pattern == "르" else (len(lemma) - 2,)
        for start in starts:
            if start > 0 and target.startswith(lemma[:start]) and (
                    lemma[start:], target[start:], kind, pattern) in roots:
                yield key
                break


def confirmed_vowel_roots(edges, direct):
    # 어근은 기초사전의 양방향 참조와 두 사전의 동일 원뜻에 대한 사동 지시를 대조한다.
    # 결과 뜻 번호는 판본마다 달라질 수 있어 이 근거만으로 결과 행을 내보내지 않는다.
    return {key[:5] for key, (_, repeated) in edges.items()
            if key[6] == "모음 교체" and len(key[0]) == 2 and key[:3] in direct and not repeated}


SHORT_FORM = re.compile(r"‘<sense_no>([0-9]+)</sense_no>([가-힣-]+)’의 준말\.")


class VoiceIndex:
    def __init__(self, standard):
        self.standard = standard
        self.bases = {}
        self.group_orders = {}
        self.links = set()
        self.incomplete_links = set()
        self.word_links = {}
        self.shorts = {}
        self.rieul_shorts = {}
        self.vowel_shorts = set()
        self.pattern_backlinks = set()
        self.backlinks = set()
        self.word_backlinks = set()

    def observe(self, item, records):
        for record in records:
            if record.pos not in ("VV", "VA") or record.lexical_status != "일반어":
                continue
            lemma, forms = record.lemma, record.conjugations
            if record.pos == "VV" and (target := alternating_target(lemma, forms)):
                pattern, targets = "ㄷ", (target,)
            elif targets := rieul_targets(lemma, forms, record.pos):
                pattern = "ㄹ"
            elif targets := regular_targets(lemma, forms, record.pos):
                # -는 활용을 확인하지 못한 ㅁ 어간은 합성 동사로 상속하지 않는다.
                pattern = "ㅁ" if record.pos == "VV" and lemma[:-1] + "는" not in forms else "규칙"
            elif target := reu_target(lemma, forms):
                pattern, targets = "르", (target,)
            elif (target := vowel_causative_target(lemma, forms)) and (
                    record.pos == "VV" or (ord(lemma[-2]) - ord("가")) % (21 * 28) == 18 * 28):
                pattern, targets = "모음 교체", (target,)
                if record.pos == "VV" and (ord(lemma[-2]) - ord("가")) % (21 * 28) in (0, 18 * 28):
                    targets += (lemma[:-1] + "이다",)
            elif record.pos == "VV" and (contracted := contracted_ou_target(lemma, forms)):
                pattern, targets = contracted
            elif record.pos == "VV" and (target := contracted_ae_e_target(lemma, forms)):
                pattern, targets = "ㅐ·ㅔ", (target, lemma[:-1] + "우다")
            elif (record.pos == "VV" and len(lemma) >= 2 and "가" <= lemma[-2] <= "힣"
                  and (ord(lemma[-2]) - ord("가")) % (21 * 28) == 6 * 28
                  and lemma[:-1] in forms and lemma[:-1] + "니" in forms):
                pattern, targets = "ㅕ", (lemma[:-1] + "이다",)
            elif record.pos == "VV" and (targets := contracted_i_targets(lemma, forms)):
                pattern = "ㅣ"
            elif record.pos == "VV" and (targets := wi_targets(lemma, forms)):
                pattern = "ㅟ"
            else:
                pattern, targets = "ㅂ", bieup_targets(lemma, forms, record.pos)
            # -리다·-히다·-이다·-기다도 ㅣ 어간이므로 두 역할을 독립적으로 확인한다.
            result = record.pos == "VV" and (
                lemma.endswith(("리다", "히다", "이다", "기다"))
                or pattern == "ㅟ"
                or (lemma.endswith("추다") and all(
                    lemma[:-2] + ending in forms for ending in ("추어", "춰", "추니")
                ))
                or (lemma.endswith("우다") and all(
                    lemma[:-2] + ending in forms for ending in ("우어", "워", "우니")
                ))
            )
            # 준말에는 ㄹ 탈락형만 실리기도 한다. 본말과 같은 결과를 쓰는 경우에만 대조한다.
            short_stem = (record.pos == "VV" and len(lemma) >= 2 and "가" <= lemma[-2] <= "힣"
                          and (ord(lemma[-2]) - ord("가")) % 28 == 8
                          and lemma[:-2] + chr(ord(lemma[-2]) - 8) + "니" in forms)
            vowel_short = pattern in ("ㅣ", "ㅚ") or (
                           record.pos == "VV" and len(lemma) >= 2 and "가" <= lemma[-2] <= "힣"
                           and (ord(lemma[-2]) - ord("가")) % (21 * 28) in (28, 7 * 28, 19 * 28)
                           and lemma[:-1] + "어" in forms and lemma[:-1] + "니" in forms)
            if not targets and not result and not short_stem and not vowel_short:
                continue
            if record.pos == "VV":
                code = item.findtext("target_code")
                short_patterns = {}
                if self.standard:
                    if short_stem or pattern == "르":
                        for group in item.findall("word_info/pos_info/comm_pattern_info"):
                            numbers = [s.findtext("sense_code") for s in group.findall("sense_info")]
                            if short_stem:
                                for number in numbers:
                                    short_patterns[number] = group.findtext("comm_pattern_code")
                            for link in group.findall("lexical_info"):
                                if link.findtext("type") == "준말" and link.findtext("unit") == "공통 문형":
                                    destination = link.findtext("link_target_code")
                                    if destination:
                                        self.pattern_backlinks.update((n, destination) for n in numbers)
                    for link in item.findall("word_info/lexical_info"):
                        if link.findtext("type") == "준말" and link.findtext("unit") == "어휘":
                            self.word_backlinks.add((code, link.findtext("link_target_code")))
                    for sense in item.findall("word_info/pos_info//sense_info"):
                        for link in sense.findall("lexical_info"):
                            if link.findtext("type") == "준말" and link.findtext("unit") == "의미":
                                self.backlinks.add((sense.findtext("sense_code"), link.findtext("link_target_code")))
                else:
                    for link in item.findall("senseInfo/relation_info"):
                        if link.findtext("type") == "준말":
                            self.backlinks.add((code, link.findtext("link_target_code")))
            for number, identifier, lemma, pos, original in senses(item, self.standard):
                if pos != record.pos or lemma != record.lemma:
                    continue
                if targets:
                    if not self.standard and (order := item.findtext("group_order")):
                        self.group_orders[number] = order
                    entry = identifier, lemma, pos, targets, pattern, original
                    if self.bases.setdefault(number, entry) != entry:
                        raise ValueError(f"원뜻 번호 충돌 {number}")
                if pos == "VV" and (match := SHORT_FORM.fullmatch(original)):
                    full, written = match.groups()
                    key = full, normalize_headword(written)[0]
                    self.shorts.setdefault(key, set()).add((lemma, number, identifier))
                    if vowel_short:
                        self.vowel_shorts.add((lemma, number, identifier))
                    if short_stem:
                        self.rieul_shorts[lemma, number, identifier] = short_patterns.get(number)
                if result:
                    self.observe_reference(identifier, number, lemma, original)

    def observe_reference(self, identifier, number, lemma, original):
        if match := REFERENCE.search(original):
            base, written, kind = match.groups()
            self.links.add((identifier, number, lemma, base, written.removesuffix("_"),
                            kind, original[:match.start()].strip()))
        elif self.standard and (match := MISSING_PARTICLE.search(original)):
            self.incomplete_links.add((identifier, number, lemma, *match.groups(),
                                       original[:match.start()].strip()))
        elif self.standard and lemma.endswith("히다") and (match := WORD_CAUSATIVE.search(original)):
            self.word_links[number] = (identifier, lemma, *match.groups(), original[:match.start()].strip())

    def resolved_links(self, opened, open_links):
        yield from self.links
        # 우리말샘은 항목 번호가 곧 뜻 번호다. 같은 풀이와 온전한 지시가 모두 필요하다.
        for link in self.incomplete_links:
            if link[-1] and (link[1], *link[1:]) in open_links:
                yield link
        # 표준 단어의 모든 뜻으로 확장하지 않고 상대 판본이 특정한 원뜻 하나씩 확인한다.
        if not self.word_links:
            return
        for lemma, pos, target, kind, base, result, pattern in opened:
            if (pos, kind, pattern) != ("VV", "사동", "규칙") or result not in self.word_links:
                continue
            identifier, written_target, source, written, definition = self.word_links[result]
            if (target == written_target and base in self.bases
                    and self.bases[base][:3] == (source, lemma, pos)):
                yield identifier, result, target, base, written, kind, definition

    def edges(self, opened=(), open_links=()):
        edges = {}
        for target_id, result, target, base, written, kind, definition in self.resolved_links(opened, open_links):
            if base not in self.bases:
                continue
            source_id, lemma, pos, expected, pattern, original = self.bases[base]
            if written.endswith("」"):
                written, _, order = written[:-1].partition("「")
                if self.group_orders.get(base) != order:
                    continue
            if pattern == "모음 교체" and target.endswith("이다"):
                if kind != "피동":
                    continue
                pattern = "ㅏ" if (ord(lemma[-2]) - ord("가")) % (21 * 28) == 0 else "ㅡ"
            if (pos == "VA" or target.endswith("추다")) and kind != "사동":
                continue
            if pattern in ("ㅣ", "ㅕ", "ㅁ") and kind != ("사동" if target.endswith("우다") else "피동"):
                continue
            if pattern in ("ㅟ", "ㅐ·ㅔ") and target.endswith("우다") and kind != "사동":
                continue
            if (pattern in ("ㅂ", "모음 교체") or (pattern == "ㄹ" and target.endswith("이다"))) and kind != "사동":
                continue
            if target in expected and normalize_headword(written)[0] == lemma:
                key = lemma, pos, target, kind, base, result, pattern
                repeated = bool(original) and original.split() == definition.split()
                evidence = (source_id, target_id), repeated
                if edges.setdefault(key, evidence) != evidence:
                    raise ValueError(f"표제어 번호 충돌 {key}")
        return edges

    def unique_results(self, edges):
        definitions = {number: definition for _, number, _, _, _, _, definition in self.links}
        results = {}
        for edge in edges:
            lemma, pos, target, kind, base, result, pattern = edge
            key = lemma, pos, target, kind, base, pattern
            # 단어 단위 참조는 결과 번호를 바꾸어 연결할 근거가 없다.
            original = self.bases[base][-1].split()
            definition = definitions.get(result, "").split()
            if key in results or not original or not definition or definition == original:
                results[key] = None
            else:
                results[key] = edge, original, definition
        return results

    def shortened(self, edges):
        matches = {}
        for edge, ((source_id, target_id), repeated) in edges.items():
            lemma, pos, target, kind, base, result, pattern = edge
            if repeated:
                continue
            # 싸이다와 쌓이다는 모두 쌔다로 줄지만 본말과 원뜻은 따로 대조한다.
            ah = (pattern == "규칙" and kind == "피동" and target == lemma[:-1] + "이다"
                  and (ord(lemma[-2]) - ord("가")) % (21 * 28) == 27)
            ui_causative = pattern == "모음 교체" and (ord(lemma[-2]) - ord("가")) % (21 * 28) == 18 * 28
            if pattern in ("ㅡ", "ㅏ", "ㅕ", "ㅗ") or ui_causative or ah:
                # ㅕ + 이의 준말은 ㅖ(폐다)와 ㅣ(키다)가 각각 등재되어 있다.
                if pattern == "ㅕ":
                    offsets = (28, 14 * 28)
                elif pattern == "ㅗ":
                    offsets = (3 * 28,)  # ㅗ + 이 → ㅚ
                else:
                    offsets = (1,) if ah else (28,)
                for ref in self.shorts.get((result, target), ()):
                    derived, sense, code = ref
                    if ref not in self.vowel_shorts or not any(
                        derived == lemma[:-2] + chr(ord(lemma[-2]) + offset) + "다" for offset in offsets
                    ):
                        continue
                    if (result, sense) not in self.backlinks and (target_id, code) not in self.word_backlinks:
                        continue
                    key = edge, lemma, derived
                    value = (base, sense, source_id, code)
                    if matches.setdefault(key, value) != value:
                        matches[key] = None
                if not ah:
                    continue
            if pos != "VV" or pattern not in ("규칙", "ㄹ", "르"):
                continue
            for short, number, identifier in self.shorts.get((base, lemma), ()):
                linked = (base, number) in self.backlinks or (source_id, identifier) in self.word_backlinks
                ref = short, number, identifier
                if (pattern == "르" and target == short[:-1] + "리다" and ref in self.rieul_shorts
                        and (linked or (base, self.rieul_shorts[ref]) in self.pattern_backlinks)):
                    key = edge, short, target
                    value = (number, result, identifier, target_id)
                    if matches.setdefault(key, value) != value:
                        matches[key] = None
                entry = self.bases.get(number)
                if not linked or not entry or entry[4] != pattern:
                    continue
                for derived, sense, code in self.shorts.get((result, target), ()):
                    if (result, sense) not in self.backlinks and (target_id, code) not in self.word_backlinks:
                        continue
                    if derived not in entry[3] or derived[-2:] != target[-2:]:
                        continue
                    # 준말의 뜻 순서가 판본마다 달라도 본말 두 뜻이 같아야 한다.
                    key = edge, short, derived
                    value = (number, sense, identifier, code)
                    if matches.setdefault(key, value) != value:
                        matches[key] = None
        return matches

    def aligned_edges(self, other):
        opened = other.edges()
        standard = self.edges(opened, other.links)
        left_shorts = self.shortened(standard)
        right_shorts = other.shortened(opened)
        candidates = self.unique_results(standard)
        for key, right in other.unique_results(opened).items():
            left = candidates.get(key)
            if left and right and left[0] != right[0] and left[1:] == right[1:]:
                # 두 원문과 직접 지시가 일치하면 우리말샘 결과 번호로 대조한다.
                standard[right[0]] = standard.pop(left[0])
        round_compounds = set(compound_relations(
            {edge for edge in standard.keys() & opened.keys() if edge[6] == "ㅗ"
             and not (standard[edge][1] and opened[edge][1])}
        ))
        for key in left_shorts.keys() & right_shorts.keys():
            if not left_shorts[key] or not right_shorts[key]:
                continue
            edge, lemma, target = key
            if edge[6] == "ㅗ" and len(lemma) > 2 and edge not in round_compounds:
                continue
            base, result = right_shorts[key][:2]
            pair = lemma, edge[1], target, edge[3], base, result, "준말"
            standard[pair] = left_shorts[key][2:], False
            opened[pair] = right_shorts[key][2:], False
        return standard, opened


def write_voice_senses(path, standard, opened, records):
    direct = {(r.lemma, r.pos, target) for r in records
              for target, _ in r.related_voice_derivations}
    with path.open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["원형", "품사", "결과", "표준원형", "표준결과", "우리말샘원뜻", "우리말샘결과뜻", "관계"])
        common = standard.keys() & opened.keys()
        # 두 사전이 모두 원뜻을 반복하면 규칙 동사의 논항 변화를 별도로 검토한다.
        common = {key for key in common
                  if key[6] not in ("규칙", "르", "ㄹ", "모음 교체", "ㅏ", "ㅗ", "ㅚ", "ㅜ", "ㅣ", "ㅟ", "ㅡ", "ㅐ·ㅔ", "ㅕ", "ㅁ")
                  or not (standard[key][1] and opened[key][1])}
        selected = {key for key in common if (key[1] == "VA" and key[6] != "모음 교체") or key[6] in ("ㄷ", "ㄹ", "준말")
                    or key[2].endswith("추다") or key[6] in ("ㅟ", "ㅡ", "ㅜ", "ㅚ", "ㅐ·ㅔ", "ㅕ", "ㅁ")
                    or (key[6] in ("ㅗ", "ㅣ") and len(key[0]) == 2)
                    or (key[6] == "규칙" and len(key[0]) == 2
                        and (key[2].endswith(("리다", "이다", "기다"))
                             or (key[2].endswith("히다") and key[3] == "사동")))}
        confirmed = confirmed_vowel_roots(standard, direct) & confirmed_vowel_roots(opened, direct)
        selected.update(compound_relations(common, (
            (a, b, kind, "모음 교체") for a, _, b, kind, _ in confirmed
        )))
        for key in sorted(selected):
            if key[:3] not in direct:
                writer.writerow([*key[:3], *standard[key][0], *key[4:6], key[3]])
