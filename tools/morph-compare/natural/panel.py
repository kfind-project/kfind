"""이전 검토 자료를 제외하고 신규 원문과 교정문을 별도로 봉인한다."""

import argparse
import base64
import csv
import hashlib
import json
import re
import subprocess
import tarfile
import tomllib
from collections import Counter
from pathlib import Path

import corpus
from freeze import PRIVATE, agrees, corrections, offset
from reserve import proposals


def sources():
    path = corpus.checked(
        (corpus.WORK / "pyko.tar.gz"),
        "https://codeload.github.com/python/python-docs-ko/tar.gz/3d98d1a0dda73abc2a5c14f7bc35bfed5424c223",
        "9bdf8f17d5413df2ddd836b5eb38f10803dc0e1909bb9d0c8666bd96cf457964",
    )
    with tarfile.open(path) as tf:
        for member in tf:
            if member.name.endswith(".po"):
                content = tf.extractfile(member).read().decode()
                for i, block in enumerate(content.split("\n\n")):
                    m = re.search(r'^msgstr (".*"(?:\n".*")*)$', block, re.MULTILINE)
                    if (
                        m
                        and "#, fuzzy" not in block
                        and 'msgid ""\nmsgstr' not in block
                    ):
                        yield (
                            "technical",
                            member.name,
                            i,
                            "".join(map(json.loads, m[1].splitlines())),
                        )
    path = corpus.checked(
        (corpus.WORK / "ko-texts.toml"),
        "https://raw.githubusercontent.com/baba9811/typerlude/cad944aa16bcf1eaa65c448b65d81f002110192d/assets/content/ko-texts.toml",
        "1b61acb2b52d3aba0d0054eab5299c45dc862a5af6d2eb3320468d81f1a9940d",
    )
    for item in tomllib.loads(path.read_text())["items"]:
        if "classic" in item["tags"] and item["id"] != "ko-text-classic-lucky-day":
            for i, line in enumerate(item["text"].splitlines()):
                yield "literature", item["id"], i, line
    for part, digest in [
        ("train", "9fd1d5d3af73bd06648283be00c87d1b6f6eee90e4854f285df68d0bd5ae91d8"),
        ("dev", "b6a0ae0c370e21687f7eef0fdea872a328bb2ecbdb020c546cb870d28606bf80"),
    ]:
        path = corpus.checked(
            (corpus.WORK / f"sts-{part}.json"),
            f"https://raw.githubusercontent.com/KLUE-benchmark/KLUE/3efd98708a40ff49251fddde35453f8fbb11f536/klue_benchmark/klue-sts-v1.1/klue-sts-v1.1_{part}.json",
            digest,
        )
        for row in json.loads(path.read_text()):
            domain, method = row["source"].split("-")
            if domain in ("airbnb", "policy"):
                for field in (
                    ["sentence1", "sentence2"] if method == "sampled" else ["sentence1"]
                ):
                    yield (
                        "community" if domain == "airbnb" else "administration",
                        row["guid"],
                        field,
                        row[field],
                    )
    path = corpus.checked(
        (corpus.WORK / "nsmct.tsv"),
        "https://raw.githubusercontent.com/e9t/nsmc/cc0670e872d4ac27bfe36c87456783004b39ef6c/ratings_test.txt",
        "8ac9f64052f11dbf6ae0acb5e038f03d90a76f0eda7820cfb3a92d02edfcebda",
    )
    with path.open() as f:
        for row in csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE):
            yield "nonstandard", "nsmct/" + row["id"], "document", row["document"]
    for name in ("klue-nli.json", "nsmc.tsv"):
        for genre, doc, lines in corpus.units(name):
            if genre == "encyclopedia":
                continue
            for loc, line, _ in lines:
                yield (
                    "nonstandard" if genre == "review" else genre,
                    name + "/" + doc,
                    loc,
                    line,
                )


def labels(text, num):
    yield from proposals(text, num)
    for m in re.finditer(
        r"(?<!\w)(사람|사랑|시간|얼굴|소리|생각|마음|세상|여자|남자|어머니|아버지|친구|눈|손|말|방|집|길|물|문|돈|일|밤|바람|하늘|산|아이|머리|형|마을|분|책|침대|화장실|숙소|방문|여행|위치|건물|공간|이용|시설|교통|지원|사업|계획|대상|지역|정책|정부|기준|국민|관리|제도|경우|서비스|기관|교육|안전|개발|산업|경제|문화|환경|함수|객체|모듈|인자|메서드|문자열|파일|값|유형|예외|클래스|목록)(에서부터|에서는|에서도|으로는|에는|에도|로는|에게|에서|으로|까지|부터|은|는|이|가|을|를|과|와|의|에|로|도|만)(?!\w)",
        text,
    ):
        if text.count(m[1]) == 1 and agrees(*m.groups()):
            yield "n:" + m[1], [offset(text, *m.span())], "particle"
            if (
                m[2] == "가"
                and text.count("가") == 1
                and not re.search("[간갈갑갔감갔다]", text)
            ):
                yield "v:가다", [], "collision"


def extracted(counts, docs, leak, roundtrip):
    process = subprocess.Popen(
        [roundtrip], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
    )
    try:
        for genre, doc, lines in corpus.units("ynat.json"):
            if counts.total() >= 4000:
                break
            for loc, t, _ in lines:
                text = t.strip()
                if not 15 <= len(text) <= 90 or PRIVATE.search(text) or "\n" in text:
                    continue
                ident = "ynat.json/" + doc
                if ident in docs:
                    continue
                cases = list(labels(text, counts.total()))
                if not cases:
                    continue
                print(text, file=process.stdin, flush=True)
                data = process.stdout.readline()
                if not data:
                    raise ValueError(loc)
                raw = base64.b64decode(data).decode()
                if "".join(text.split()) != "".join(raw.split()) or " ".join(
                    text.split()
                ) == " ".join(raw.split()):
                    continue
                if not leak.insert([text, raw]):
                    continue
                docs.add(ident)
                yield ident, loc, text, raw, cases
    finally:
        process.stdin.close()
        if process.wait():
            raise ValueError("PDFKit")


def project(text, raw, aligned, a, b):
    start = len("".join(text.encode()[:a].decode().split()))
    end = len("".join(text.encode()[:b].decode().split()))
    return offset(raw, aligned[start], aligned[end - 1] + 1)


def write_pair(
    blind,
    key,
    counts,
    queries,
    doc,
    loc,
    genre,
    version,
    body,
    query,
    spans,
    kind,
    **extra,
):
    index = counts.total()
    record = {
        "index": index,
        "id": doc,
        "location": loc,
        "group": genre,
        "version": version,
        "text": body,
        "query": query,
        "sha256": hashlib.sha256(body.encode()).hexdigest(),
    }
    label = {
        "index": index,
        "spans": spans,
        "kind": kind,
        **extra,
        "seen": query in queries,
        "review": "pending",
    }
    print(json.dumps(record, ensure_ascii=False), file=blind)
    print(json.dumps(label, ensure_ascii=False), file=key)
    counts[genre] += 1


def generate(args):
    corpus.WORK = args.cache
    extra = args.panel == "spacing"
    leak = corpus.Leakage()
    docs, queries = set(), set()
    for path in args.history:
        for row in map(json.loads, path.open()):
            docs.add(row.get("document", row.get("id")))
            leak.insert(
                [
                    row[k]
                    for k in ("text", "raw", "original", "corrected")
                    if isinstance(row.get(k), str)
                ],
                history=True,
            )
            queries.update(c["query"] for c in row.get("cases", [row]) if "query" in c)
    folder = args.folder
    folder.mkdir()
    counts = Counter()
    with (
        (folder / "blind.jsonl").open("x") as blind,
        (folder / "key.jsonl").open("x") as key,
    ):
        if args.panel == "pdf":
            for doc, loc, text, raw, cases in extracted(
                counts, docs, leak, args.roundtrip
            ):
                for query, spans, kind in cases:
                    if counts.total() >= 4000:
                        break
                    aligned = [j for j, c in enumerate(raw) if not c.isspace()]

                    for version, body, gold in [
                        ("pdf", raw, [project(text, raw, aligned, *p) for p in spans]),
                        ("source", text, spans),
                    ]:
                        write_pair(
                            blind,
                            key,
                            counts,
                            queries,
                            doc,
                            loc,
                            version,
                            version,
                            body,
                            query,
                            gold,
                            kind,
                        )

        else:
            for genre, doc, loc, line in sources():
                limit = {"administration": 1994, "community": 1978}.get(genre, 2000)
                text = line.strip()
                if (
                    (extra and genre != "nonstandard")
                    or doc in docs
                    or counts[genre] >= limit
                    or not 10 <= len(text) <= 350
                    or PRIVATE.search(text)
                ):
                    continue
                variants = []
                if genre == "nonstandard":
                    change = corrections(text, Counter())
                    if not change and not extra:
                        continue
                    if not change:
                        m = re.search(
                            r"(?<!\w)(영화|연기|배우|작품|감독|스토리|내용|장면|마지막|결말|음악|평점|대사|시간|영상|드라마|액션|주인공|사람|인생|감동|배경|캐릭터|소재|연출|코미디|이야기)(이|가|은|는|을|를|도|만|에|의)?(?=너무|정말|진짜|완전|아주|그냥|역시|제일|다시|보고|봤|보니|보는|보고싶|재미|재밌|좋|최고|싫|같|아니|없는|있어|하고싶|때문|중에|중에서|중가장)",
                            text,
                        )
                        if (
                            not m
                            or text.count(m[1]) != 1
                            or not agrees(*m.groups())
                            or "영하" in text
                        ):
                            continue
                        a, b = m.span()
                        edit = {
                            "original": offset(text, b, b),
                            "corrected": offset(text, b, b),
                            "reason": "명사구 뒤 누락된 공백",
                        }
                        edit["corrected"][1] += 1
                        for version, body in [
                            ("original", text),
                            ("corrected", text[:b] + " " + text[b:]),
                        ]:
                            variants.append(
                                (
                                    version,
                                    body,
                                    {
                                        "n:" + m[1]: (
                                            [offset(text, a, b)],
                                            "spacing",
                                            edit,
                                        ),
                                        "영하": ([], "control", edit),
                                    },
                                )
                            )
                    else:
                        kind, edit, versions = change
                        for version, body, cases in versions:
                            variants.append(
                                (
                                    version,
                                    body,
                                    {
                                        c["query"]: (
                                            [a["span"] for a in c["gold"]],
                                            kind,
                                            edit,
                                        )
                                        for c in cases
                                    },
                                )
                            )
                else:
                    cases = {}
                    for query, spans, kind in labels(text, counts.total()):
                        cases.setdefault(query, (spans, kind, None))
                    if not cases:
                        continue
                    variants.append(("raw", text, cases))
                if not leak.insert([v[1] for v in variants]):
                    continue
                for version, body, cases in variants:
                    for query, (spans, kind, edit) in cases.items():
                        if counts[genre] >= limit:
                            break
                        write_pair(
                            blind,
                            key,
                            counts,
                            queries,
                            doc,
                            loc,
                            genre,
                            version,
                            body,
                            query,
                            spans,
                            kind,
                            edit=edit,
                        )

    manifest = {
        "counts": counts,
        "leakage": leak.counts,
        "history": [corpus.sha256(Path(p)) for p in args.history],
        "packets": {p.name: corpus.sha256(p) for p in folder.glob("*.jsonl")},
    }
    with (folder / "manifest.json").open("x") as out:
        json.dump(manifest, out, indent=2)
    print(counts, manifest["packets"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", choices=["source", "pdf", "spacing"])
    parser.add_argument("folder", type=Path)
    parser.add_argument("history", type=Path, nargs="+")
    parser.add_argument("--cache", type=Path, default=corpus.WORK)
    parser.add_argument("--roundtrip", type=Path, default=corpus.WORK / "roundtrip")
    generate(parser.parse_args())
