"""고정 ZIP을 스트리밍하고 경계를 보존한 동사 근거만 기록한다."""
import csv
import io
import json
import os
import platform
import re
import sys
import tarfile
import tomllib
import unicodedata
import zipfile
from collections import Counter
from pathlib import Path

import import_nikl
import nikl_import as nikl

MECAB = "mecab-ko-dic-2.1.1-20180720"
DIGEST = "fd62d3d6d8fa85145528065fabad4d7cb20f6b2201e71be4081a4e9701a5b330"


def write_table(path, header, rows):
    with path.open("w", encoding="utf8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(header.split())
        writer.writerows(sorted(set(rows)))


def roots(origin):
    match = re.fullmatch(r"←([가-힣]+)-\+-([아어여])\+([가-힣]+)-", origin)
    return "+".join(match.groups()) if match else ""


def evidence(item, record):
    if record.source == "krdict":
        raw = nikl.direct_feat(item.find("Lemma"), "writtenForm")
        origin = item.find(".//feat[@att='origin']")
        return (raw, record.raw_homonym, ",".join(s.get("val", "") for s in item.findall("Sense")),
                "", origin is not None, False, "",
                item.find("RelatedForm") is not None or item.find(".//SenseRelation") is not None,
                item.find(".//feat[@att='syntacticPattern']") is not None,
                item.find(".//feat[@att='syntacticAnnotation']") is not None)
    code = record.source_id.split(":")[-1]
    if record.source == "stdict":
        word = item.find("word_info")
        pos = next(p for p in word.findall("pos_info")
                   if p.findtext("pos_code", "").strip() == code or ":" not in record.source_id)
        senses = nikl.descendant_texts(pos, [".//sense_code"])
    else:
        word = item.find("wordInfo")
        pos = item.findall("senseInfo")[int(code) - 1]
        senses = nikl.descendant_texts(pos, ["sense_no"])
    origin = word.findtext("origin", "").strip()
    return (word.findtext("word"), word.findtext("word_no") or record.raw_homonym,
            ",".join(senses), ",".join(nikl.descendant_texts(pos, [".//cat"])),
            bool(origin), "＜" in origin or "<" in origin or word.find("history_info") is not None,
            roots(origin), pos.find(".//relation_info") is not None or pos.find(".//lexical_info") is not None,
            pos.find(".//pattern") is not None, pos.find(".//grammar") is not None)


def scan(path, spec, rows):
    source = spec["name"]
    adapter = getattr(import_nikl, source + "_record")
    counts = Counter()
    statuses = Counter()

    def capture(item):
        records = [r for r in adapter(item) if r.pos == "VV"]
        if not records:
            counts["no_importable_VV"] += 1
        if source == "krdict" and nikl.direct_feat(item, "partOfSpeech") == "보조 동사":
            counts["auxiliary"] += 1
            for field in ("annotation", "syntacticAnnotation", "syntacticPattern"):
                counts["auxiliary_"+field] += int(item.find(f".//feat[@att='{field}']") is not None)
        for r in records:
            counts["non_hangul_or_empty_stem"] += int(not re.fullmatch("[가-힣]+다", r.lemma))
            fields = evidence(item, r)
            raw, _, _, cat, origin, history, link, related, pattern, grammar = fields
            flags = dict(boundary=any(c in raw for c in "-^ "), category=cat, origin=origin,
                         history=history, roots=link, related=related, pattern=pattern,
                         grammar=grammar, forms=r.conjugations)
            counts.update({key: int(bool(value)) for key, value in flags.items()})
            statuses[r.lexical_status] += 1
            rows.append((r.lemma, source, r.source_id, r.lexical_status, *fields, ",".join(r.conjugations)))
        return records

    records, stats = nikl.import_snapshot(
        source, path, "LexicalEntry" if source == "krdict" else "item", capture,
        spec["sanitized_byte_count"], tuple(spec["sanitized_locations"]), spec["sha256"])
    if stats.item_count != spec["item_count"]:
        raise ValueError(source)
    with zipfile.ZipFile(path) as archive:
        xml = sum(name.endswith(".xml") for name in archive.namelist())
    return records, dict(file=spec["filename"], sha256=stats.sha256, bytes=path.stat().st_size,
                         xml=xml, items=stats.item_count, sanitized=stats.sanitized_byte_count,
                         verbs=len(records), status=statuses, counts=counts)


def mecab(path, rows, out):
    if nikl.file_sha256(path) != DIGEST:
        raise ValueError("MeCab SHA-256")
    counts = Counter()
    segments = []
    with tarfile.open(path) as archive:
        for name in ("VV", "VX", "Inflect"):
            stream = archive.extractfile(f"{MECAB}/{name}.csv")
            for index, row in enumerate(csv.reader(io.TextIOWrapper(stream, encoding="utf8")), 1):
                counts[name] += 1
                if name == "VV":
                    rows.append((row[0]+"다", "mecab", f"VV:{index}", "unknown", row[0],
                                 "", "", "", False, False, "", False, False, False, ""))
                if "/VV/" in row[-1] or name == "VX":
                    segments.append((name, index, row[0], row[-1]))
    write_table(out/"segments.tsv", "file id surface analysis", segments)
    return dict(file=path.name, sha256=DIGEST, bytes=path.stat().st_size, counts=counts,
                verbs=counts["VV"], segments=len(segments))


def main(out, downloads, archive):
    out.mkdir(parents=True, exist_ok=True)
    files = {unicodedata.normalize("NFC", p.name): p for p in downloads.iterdir()}
    sources = {"python": platform.python_version()}
    rows, records = [], []
    manifest = tomllib.loads(Path("data/enriched/MANIFEST.toml").read_text())
    for spec in manifest["source"]:
        verbs, stats = scan(files[spec["filename"]], spec, rows)
        records.extend(verbs)
        sources[spec["name"]] = stats
        print(spec["name"], len(verbs), flush=True)
    sources["mecab"] = mecab(archive, rows, out)
    nikl.write_records(out/"records.tsv", sorted(records))
    write_table(out/"evidence.tsv",
                "lemma source id status raw homonym sense cat origin history roots related pattern grammar forms", rows)
    (out/"sources.json").write_text(json.dumps(sources, indent=2, ensure_ascii=False, sort_keys=True)+"\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(os.getenv("KFIND_NIKL_DOWNLOADS") or Path.home()/"Downloads"),
         Path(sys.argv[2]))
