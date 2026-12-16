"""원문과 검색 집합을 결과 확인 전에 고정한다."""
import bz2
import csv
import hashlib
import json
import re
import subprocess
import sys
import unicodedata
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
START = "34cc2c8a49e24239e24181e75cc2b4aa88c024a4"
ROOT = Path("target/precision")
SEED = "ko-647/1/"


def digest(s):
    return hashlib.sha256((SEED+s).encode()).hexdigest()


def read(path):
    with path.open() as stream:
        yield from csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)


def write(path, header, rows):
    with path.open("w") as stream:
        print(*header.split(), sep="\t", file=stream)
        for row in rows:
            print(*row, sep="\t", file=stream)


def relations():
    src = subprocess.check_output(["git", "show", START+":data/rules/compound-verbs.rs"]).decode()
    for first, link, whole in re.findall(r'Compound::\w+\("(.+?)", "(.+?)", "(.+?)",', src):
        yield whole, first, link, whole[len(link):]


def fixed(path):
    parts = path.read_text().split("\x60\x60\x60tsv\n")[1:]
    assert len(parts) == 2
    for name, block in zip("AB", parts):
        content = block.split("\x60\x60\x60")[0]
        rows = list(csv.DictReader(content.splitlines(), delimiter="\t"))
        if name == "A":
            expected = set()
            for r in read(HERE.parent/"reclass/candidate-diff.tsv"):
                if r["scope"] == "다른 경로" or r["before"] != "-":
                    kind = "add" if r["before"] == "-" else "delete" if r["after"] == "-" else "replace"
                    expected.add((kind,*list(r.values())[:-1]))
            assert Counter(r["kind"] for r in rows) == dict(add=77,delete=8,replace=3)
        else:
            expected = {("review" if r["label"]=="근거부족" else "technical", *list(r.values())[:6])
                        for r in read(HERE.parent/"reclass/reclassification.tsv")
                        if r["label"]=="근거부족" or r["label"]=="성립" and
                        r["deployment"] not in ("기존표","기존경로","반영")}
            assert Counter(r["kind"] for r in rows) == dict(review=73,technical=3)
        assert len(rows) == len(expected) and expected == {tuple(r.values()) for r in rows}
        write(HERE/(name+".tsv")," ".join(rows[0]),(r.values() for r in rows))
    rs = list(relations())
    qs = sorted({q for w,f,l,h in rs for q in (w,f,h)})
    assert len(set(rs)) == 647 and len(qs)==993
    write(HERE/"queries.tsv", "lemma keys", ((q,",".join(f"{w}/{f}/{role}"
        for w,f,l,h in rs for role,v in zip("WFH",(w,f,h)) if v==q)) for q in qs))


def documents(path):
    if path.suffix==".csv":
        csv.field_size_limit(sys.maxsize)
        with path.open() as stream:
            for r in csv.DictReader(stream):
                yield r["article_id"],r["content"].replace("\\n","\n")
        return
    with bz2.open(path) as stream:
        for _,page in ET.iterparse(stream):
            if not page.tag.endswith("}page"):
                continue
            if page.findtext("{*}ns")=="0" and page.find("{*}redirect") is None:
                yield page.findtext("{*}id"),page.findtext("{*}revision/{*}text") or ""
            page.clear()


def marks(text):
    key = re.sub("[^가-힣]","",text)
    if len(key)<6:
        return []
    # 문장부호·숫자·공백과 양 끝의 작은 변형을 무시한다.
    return [hashlib.blake2b(v.encode(),digest_size=12).digest()
            for v in ([key[2:-2]] if len(key)>=18 else [key])]


def corpus():
    seen = set()
    for path in sorted(Path("target/corpora").glob("*.conllu")):
        for s in path.read_text().splitlines():
            if s.startswith("# text = "):
                seen.update(marks(s[9:]))
    for path in Path("target").glob("nsmc*.tsv"):
        for s in path.read_text().splitlines():
            seen.update(marks(s.split("\t")[1]))
    for path in ("ynat.json","klue-nli.json"):
        for r in json.loads((Path("target")/path).read_text()):
            for key in ("title","premise","hypothesis"):
                seen.update(marks(r.get(key,"")))
    for path in [*HERE.parent.rglob("*.tsv"),*HERE.parent.rglob("*.mjs")]:
        if HERE in path.parents and path.name not in {"A.tsv", "B.tsv", "queries.tsv"}:
            continue
        for line in path.read_text().splitlines():
            for field in re.split('[\t"]',line):
                seen.update(marks(field))
    files = {s: (ROOT/(s+".txt")).open("w") for s in ("dev","gold","test","reserve")}
    counts = Counter()
    with (ROOT/"locations.tsv").open("w") as ids:
        print("split\tdoc\tpart\thash",file=ids)
        for filename in ("kowikinews.bz2","kowikisource.bz2","petition.csv"):
            path = ROOT/filename
            with path.open("rb") as stream:
                print(filename,hashlib.file_digest(stream,"sha256").hexdigest(),flush=True)
            for id_,body in documents(path):
                doc = path.stem+"/"+id_
                b = int(digest(doc)[:8],16)%100
                split = "dev" if b<4 else "gold" if b<14 else "reserve" if b<24 else "test"
                for i,line in enumerate(re.split(r"(?<=[.!?。])\s+|\n+",body)):
                    s = line.strip()
                    if not (10<=len(s)<=160 and " " in s and s.isprintable()):
                        continue
                    if re.search(r"[\[\]{}<>|@]|https?:|[0-9][0-9 -]{7,}|[ᄀ-ᇿ]",s):
                        continue
                    if len(re.findall("[가-힣]",s)) < len(s)*0.55:
                        continue
                    m = marks(s)
                    if not m or seen.intersection(m):
                        continue
                    seen.update(m)
                    counts[path.stem,split]+=1
                    print(s,file=files[split])
                    print(split,doc,i,hashlib.sha256(s.encode()).hexdigest(),sep="\t",file=ids)
            print(counts,flush=True)
    for stream in files.values():
        stream.close()


if __name__=="__main__":
    if len(sys.argv)==2:
        fixed(Path(sys.argv[1]))
    else:
        corpus()
