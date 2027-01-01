"""세 사전의 표기와 원어를 성분 사전의 실제 명사 경로와 교차 검증한다."""

import argparse
import hashlib
import tomllib
from collections import defaultdict
from itertools import accumulate, pairwise
from pathlib import Path
import re
import subprocess
import sys
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).parent / "python"))
from nikl_import import (  # noqa: E402
    INVALID_XML_BYTE, KRDICT_SHA256, OPENDICT_SHA256, STDICT_SHA256,
    direct_feat, normalize_headword,
)

ROOT = Path(__file__).resolve().parents[2]
SNAPSHOTS = {
    "stdict": (STDICT_SHA256, "dc3263da4bf116c1cde3b7b95026e713861907c49640e6e2e60f0ffd18f678fb"),
    "opendict": (OPENDICT_SHA256, "c11cf06c87ad5611b68d4c74cfacd7f9e23bffc49db771e637822383b50380ee"),
    "krdict": (KRDICT_SHA256, "bb3565882c84dbd9ebcff811e6bd28086b7dd4d57ff111786eb4c587b89839bd"),
}
HANGUL = re.compile("[가-힣]+")
HANJA = re.compile("[一-龥]+")
LATIN = re.compile("[A-Za-z]+")


def entries(cache, source):
    archive, expected = SNAPSHOTS[source]
    checksum = hashlib.sha256()
    for path in sorted((cache / source / archive).rglob("*.xml")):
        raw = path.read_bytes()
        checksum.update(path.name.encode())
        checksum.update(hashlib.sha256(raw).digest())
        tree = ElementTree.fromstring(raw.replace(INVALID_XML_BYTE, b""))
        yield from tree.iter("LexicalEntry" if source == "krdict" else "item")
    if checksum.hexdigest() != expected:
        raise ValueError(f"{source} XML 판본 불일치")


class Catalog:
    def __init__(self):
        self.origins = defaultdict(set)
        self.registered = set()
        self.other = set()
        self.loans = defaultdict(dict)
        self.phrases = defaultdict(dict)
        self.spacing = {}
        self.constituents = set()
        self.conflict = set()
        self.examples = {}
        self.prefixes = defaultdict(dict)
        self.numeral_prefixes = defaultdict(dict)
        self.other_prefixes = set()
        self.letter_names = {}

    def letter(self, entry, word, origin, definition):
        pair = re.fullmatch(r"([A-Z])\|/\|([a-z])", origin)
        if (pair and pair[1].lower() == pair[2] and HANGUL.fullmatch(word)
                and re.fullmatch(r"영어 알파벳의 [가-힣]+ 번째 자모 이름\.", definition)):
            self.letter_names[word, pair[1]] = entry

    def prefix(self, source, entry, written, origin, grammar):
        form = re.sub(r"\d+$", "", written)
        if not form.endswith("-") or not HANGUL.fullmatch(form[:-1]):
            return
        prefix = form[:-1]
        grammar = {value.strip() for value in grammar if value}
        condition = "고유 명사를 포함하는 대다수 명사 앞에 붙"
        ending = "는다." if source == "krdict" else "어"
        if origin and condition + ending in grammar:
            self.prefixes[form[:-1], origin][source] = entry
        if origin and grammar == {"대다수 한자어 수사 앞에 붙" + ending}:
            self.numeral_prefixes[prefix][source, entry] = origin
        else:
            self.other_prefixes.add(prefix)

    def restricted_prefixes(self):
        for prefix in sorted(self.numeral_prefixes.keys() - self.other_prefixes):
            entries = self.numeral_prefixes[prefix]
            refs = dict(entries.keys())
            if (len(entries) == len(refs) and refs.keys() == SNAPSHOTS.keys()
                    and len(set(entries.values())) == 1):
                yield prefix, refs

    def prefix_evidence(self, word):
        for (prefix, _), refs in sorted(self.prefixes.items()):
            if refs.keys() == SNAPSHOTS.keys() and word.startswith(prefix):
                yield ":".join([str(len(prefix)), *(refs[s] for s in SNAPSHOTS)])

    def record(self, source, entry, written, tags, unit, kind, origin):
        word, _ = normalize_headword(written)
        if not HANGUL.fullmatch(word):
            return
        spelling = re.sub(r"\d+$", "", written)
        if tags & {"명사", "의존 명사", "접사", "어근"}:
            self.registered.add(word)
        if "명사" in tags:
            self.origins[word].add(origin.lower())
            if spelling == word and LATIN.fullmatch(origin) and (
                kind == "외래어" or source == "krdict"
            ):
                self.loans[word].setdefault(origin.lower(), {})[source] = entry
            elif " " not in spelling:
                self.other.add(word)
        if "명사" not in tags and unit != "구":
            return
        parts = tuple(re.split(r"[-^ ]", spelling))
        if len(parts) > 1 and all(parts) and "".join(parts) == word:
            self.constituents.update(parts)
            if self.spacing.setdefault(word, parts) != parts:
                self.conflict.add(word)
        if unit == "구" and "^" in spelling and kind == "한자어" and (
            HANJA.fullmatch(origin) and len(origin) == len(word)
            and all(parts) and "^".join(parts) == spelling
        ):
            self.phrases[word].setdefault((parts, origin), {})[source] = entry

    def read(self, cache):
        for source in ("stdict", "opendict"):
            for item in entries(cache, source):
                info = item.find("word_info" if source == "stdict" else "wordInfo")
                tags = {tag.text for tag in item.iter("pos")}
                origin = "|".join(t.text or "" for t in info.iter("original_language"))
                if source == "opendict" and tags == {"명사"} and "|/|" in origin:
                    self.letter(item.findtext("target_code"), info.findtext("word", ""),
                                origin, item.findtext(".//definition", ""))
                if "접사" in tags:
                    self.prefix(
                        source, item.findtext("target_code"), info.findtext("word", ""),
                        origin,
                        (t.text for t in item.iter("grammar")),
                    )
                self.record(
                    source, item.findtext("target_code"), info.findtext("word", ""),
                    tags, info.findtext("word_unit"),
                    info.findtext("word_type"), origin,
                )
        # 두 사전의 ^ 표기와 별도의 띄어 쓴 기초사전 표제어·용례를 구분한다.
        heads = defaultdict(list)
        rules = tomllib.loads((ROOT / "data/rules/particles.toml").read_text())
        tails = {f for r in rules["particle"] if "nominal" in r["hosts"] and r["terminal"]
                 for f in r["forms"]}
        for word, analyses in self.phrases.items():
            for parts, _ in analyses:
                heads[parts[0]].append((word, parts))
        for item in entries(cache, "krdict"):
            written = direct_feat(item.find("Lemma"), "writtenForm") or ""
            entry = item.get("val")
            if direct_feat(item, "partOfSpeech") == "접사":
                self.prefix(
                    "krdict", entry, written, direct_feat(item, "origin"),
                    (t.get("val") for t in item.iter("feat") if t.get("att") == "annotation"),
                )
            self.record(
                "krdict", entry, written, {direct_feat(item, "partOfSpeech")},
                direct_feat(item, "lexicalUnit"), "", direct_feat(item, "origin") or "",
            )
            for sentence in [written, *(turn.get("val", "") for turn in
                                        item.findall(".//SenseExample/feat[@att='example']"))]:
                for tokens in re.findall(r"[가-힣]+(?: [가-힣]+)+", sentence):
                    words = tokens.split()
                    for i, first in enumerate(words):
                        for word, parts in heads.get(first, ()):
                            j = i + len(parts) - 1
                            if j >= len(words) or tuple(words[i:j]) != parts[:-1]:
                                continue
                            if words[j] == parts[-1] or (
                                words[j].startswith(parts[-1]) and words[j][len(parts[-1]):] in tails
                            ):
                                self.examples.setdefault((word, parts), entry)

    def phrase(self, word):
        if word in self.conflict or word in self.other or len(self.phrases[word]) != 1:
            return None
        (parts, origin), refs = next(iter(self.phrases[word].items()))
        if not {"stdict", "opendict"} <= refs.keys() or (word, parts) not in self.examples:
            return None
        edges = list(accumulate(map(len, parts), initial=0))
        if any(origin[a:b] not in self.origins.get(part, ())
               for part, (a, b) in zip(parts, pairwise(edges), strict=True)):
            return None
        return edges, origin, dict(refs, krdict=self.examples[word, parts])

    def loan(self, word):
        if word in self.other or word in self.spacing or len(self.loans[word]) != 1:
            return None
        origin, refs = next(iter(self.loans[word].items()))
        if not {"stdict", "opendict"} <= refs.keys():
            return None
        for i in range(1, len(word)):
            if any(a and b and a + b == origin for a in self.origins.get(word[:i], ())
                   for b in self.origins.get(word[i:], ())):
                return None
        return origin, refs

    def cuts(self, word, origin, nodes):
        for i in range(1, len(word)):
            for a, b, c, d in [(0, i, i, len(word)), (i, len(word), 0, i)]:
                part = word[a:b]
                remainder = word[c:d]
                readings = self.origins.get(part)
                if not readings or not all(LATIN.fullmatch(x) for x in readings):
                    continue
                # 다른 표제어에서 직접 확인되는 구성 단위나 원어의 부분 일치는
                # 독립적인 결합 가능성을 검토할 수 있도록 남긴다.
                if any(x in origin for x in readings):
                    continue
                if (remainder in self.registered or remainder in self.constituents
                        or nodes.get((c, d)) != {"NNP"}):
                    continue
                if nodes.get((a, b), set()) & {"NNG", "NNP"}:
                    yield i, part, remainder


def particle_loans(catalog, forms):
    for word, origins in catalog.loans.items():
        if word in catalog.spacing or word in catalog.other or len(origins) != 1:
            continue
        origin, refs = next(iter(origins.items()))
        if len(refs) < 2 or word not in catalog.constituents:
            continue
        for i in range(1, len(word)):
            stem = word[:i]
            if word[i:] not in forms:
                continue
            readings = catalog.origins.get(stem, ())
            if not readings or any(not LATIN.fullmatch(x) or x in origin for x in readings):
                continue
            if any(len(sources) >= 2 for sources in catalog.loans.get(stem, {}).values()):
                yield word, i, refs


def generate(catalog, probe, component):
    phrases = {k: v for k in catalog.phrases if (v := catalog.phrase(k))}
    loans = {k: v for k in catalog.loans if (v := catalog.loan(k))}
    rules = tomllib.loads((ROOT / "data/rules/particles.toml").read_text())
    forms = {form for rule in rules["particle"]
             if rule["role"] == "case" and "nominal" in rule["hosts"] and rule["terminal"]
             for form in rule["forms"]}
    overlaps = defaultdict(list)
    for word, cut, refs in particle_loans(catalog, forms):
        overlaps[word].append((cut, refs))
    keys = sorted((phrases.keys() ^ loans.keys()) | overlaps.keys())
    result = subprocess.run([probe, component], input="".join(k + "\n" for k in keys),
                            text=True, capture_output=True, check=True)
    for word, line in zip(keys, result.stdout.splitlines(), strict=True):
        key, declared, *parts = line.split("\t")
        if key != word or declared not in ("0", "1"):
            raise ValueError(f"성분 조회 결과 불일치 {word}")
        if declared == "1":
            continue
        nodes = defaultdict(set)
        for part in parts:
            a, b, pos = part.split(":")
            nodes[int(a), int(b)].add(pos)
        if word in phrases:
            edges, origin, refs = phrases[word]
            if not all("NNG" in nodes.get(pair, ()) for pair in pairwise(edges)):
                continue
            crosses = [(a, b) for a, b in nodes if a not in edges and b not in edges
                       and any(a < n < b for n in edges)]
            if not crosses or any(origin[a:b] in catalog.origins.get(word[a:b], ())
                                  for a, b in crosses):
                continue
            yield word, "phrase", edges[1:-1], refs
        elif "NNG" in nodes.get((0, len(word)), ()):
            if word in loans:
                origin, refs = loans[word]
                cuts = sorted({i for i, _, _ in catalog.cuts(word, origin, nodes)})
                if cuts:
                    yield word, "loan", cuts, refs
                    continue
            valid = [(i, refs) for i, refs in overlaps.get(word, ())
                     if "NNG" in nodes.get((0, i), ())]
            if valid:
                yield word, "particle-loan", [i for i, _ in valid], valid[0][1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("component", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    expected = (ROOT / "data/generated/morphology-component-compact.sha256").read_text().strip()
    if hashlib.sha256(args.component.read_bytes()).hexdigest() != expected:
        raise ValueError("성분 사전 해시 불일치")
    catalog = Catalog()
    catalog.read(args.cache)
    lines = []
    for word, kind, edges, refs in generate(catalog, args.probe, args.component):
        prefixes = catalog.prefix_evidence(word) if kind == "phrase" else ()
        lines.append("\t".join([word, kind, ",".join(map(str, edges)),
                               *(refs.get(s, "-") for s in SNAPSHOTS), *prefixes]))
    if not lines:
        raise ValueError("생성 결과가 비었습니다")
    for prefix, refs in catalog.restricted_prefixes():
        lines.append("\t".join([prefix, "numeral-prefix", "-", *(refs[s] for s in SNAPSHOTS)]))
    if {letter for _, letter in catalog.letter_names} != set("ABCDEFGHIJKLMNOPQRSTUVWXYZ"):
        raise ValueError("영어 자모 이름 누락")
    for (word, letter), ref in sorted(catalog.letter_names.items()):
        lines.append("\t".join([word, "letter", letter, "-", ref, "-"]))
    args.output.write_text("\n".join(lines) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
