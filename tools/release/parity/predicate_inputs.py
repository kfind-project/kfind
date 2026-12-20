"""고정 원본에서 검색 대조용 JSONL을 생성한다. 원문은 로컬에만 둔다."""
import argparse
import csv
import hashlib
import io
import json
from pathlib import Path
import tarfile

HASHES = {
    "audit": "b4fe44e524c22baa6c5e5d98a6cc28f249e18dbd6204d8f5cba287eacd5e480e",
    "mecab": "fd62d3d6d8fa85145528065fabad4d7cb20f6b2201e71be4081a4e9701a5b330",
    "standard": "dc9ae5cb9a705d18864327ff2df07d22b8bf99f795d9f51ee357494c5000d042",
    "ud": "82089e23b913e742835ca6c4ca4ad17cd1e5d43fc3528b154c2f50e6fe92ec7d",
    "cards": "6564e13efbf3ce1bede25881a7aa763b10760cfea91905a64d1a406196cddefe",
    "reviews": "f6659d4f95cb369a75b061ae5051800aeae4774f6c6660e85bf746e9762f8cfd",
}
TAGS = dict(noun="n", verb="v", adjective="adj", pronoun="pro",
            numeral="num", determiner="det", adverb="adv")


def checked(path, key):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != HASHES[key]:
        raise ValueError(f"{key} SHA-256 불일치")
    return data


def write(dest, rows):
    with dest.open("x", encoding="utf-8", newline="\n") as out:
        for row in rows:
            print(json.dumps(row, ensure_ascii=False), file=out)
    print(dest.name, hashlib.sha256(dest.read_bytes()).hexdigest())


def compounds(archive, audit):
    rows = csv.DictReader(io.StringIO(audit.decode("utf-8-sig")), delimiter="\t")
    stems = {r["surface"] for r in rows
             if r["source"] == "VV.csv" and r["effective_pos"] == "VV"}
    count = 0
    result = []
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tar:
        files = {Path(m.name).name: m for m in tar if m.isfile() and m.name.endswith(".csv")}

        def source(name):
            with tar.extractfile(files[name]) as raw:
                yield from enumerate(csv.reader(io.TextIOWrapper(raw, encoding="utf-8")), 1)

        heads = {}
        for i, r in source("Inflect.csv"):
            if r[4] == "VV+EC":
                heads.setdefault(r[0], []).append([i, r[-1]])
        for name in sorted(files):
            for i, r in source(name):
                if len(r) != 12 or r[8] != "Compound" or r[4] not in ("NNG", "NNP"):
                    continue
                count += 1
                word = r[0]
                tail = r[-1].split("+")[-1].split("/")[0]
                if not (tail.endswith("기") and tail[:-1] in stems
                        and word.endswith(tail) and word != tail):
                    continue
                prefix = word[:-len(tail)]
                result.append(dict(id=f"{name}#{i}", word=word, pos=r[4],
                                   parts=r[-1], tail=tail, head=heads.get(prefix, [])))
    print("Compound", count, len(result), sum(bool(r["head"]) for r in result))
    return result


def cases(rows):
    for i, row in enumerate(rows):
        word = row["word"]
        lemma = row["tail"][:-1] + "다"
        for j, tag in enumerate(("", "v:", "adj:")):
            for k, text in enumerate((f"{word} {word}를", f"오늘은 {word}를 배웠다. {word}도 했다.")):
                yield dict(index=i * 6 + j * 2 + k, id=row["id"], query=tag + lemma, text=text)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    for key in HASHES:
        parser.add_argument("--" + key, type=Path)
    args = parser.parse_args()
    out = args.output
    out.mkdir(parents=True, exist_ok=True)
    paths = {}
    for key in HASHES:
        path = getattr(args, key)
        if path is None:
            print(key, "미실행")
        else:
            paths[key] = checked(path, key)
    if paths.keys() >= {"audit", "mecab"}:
        rows = compounds(paths["mecab"], paths["audit"])
        write(out / "sources.jsonl", rows)
        write(out / "compounds.jsonl", cases(rows))
    else:
        print("합성 명사 미실행")
    for key in ("standard", "ud", "cards", "reviews"):
        if key not in paths:
            continue
        rows = list(map(json.loads, paths[key].splitlines()))
        if key == "standard":
            rows = [dict(index=r["index"], id=r["id"], text=r["text"],
                         query=TAGS[r["pos"]] + ":" + r["query"], spans=r["gold"])
                    for r in rows if r["text"]]
            rows.sort(key=lambda r: r["query"])
        write(out / (key + ".jsonl"), rows)


if __name__ == "__main__":
    main()
