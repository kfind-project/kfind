"""승인 관계가 실제로 등장하는 어절의 원문 범위를 검색 전에 고정한다."""
import sys
from pathlib import Path
from collections import defaultdict, Counter
from compound_population import TABLE, read, write_table

out, corpus = map(Path, sys.argv[1:])
h = TABLE.parent / "reclass"
lookup = defaultdict(list)
for name in ("reclassification", "additional"):
    for row in read(h / (name + ".tsv")):
        lookup[row["whole"][:-1]].append(row)

hits = []
groups = Counter()
for path in sorted(corpus.glob("ko_*-ud-*.conllu")):
    for line in path.read_text().splitlines():
        if line.startswith("# sent_id = "):
            sid = line[12:]
        if line.startswith("# text = "):
            text = line[9:]
            cursor = 0
        fields = line.split("\t")
        if len(fields) != 10 or not fields[0].isdigit():
            continue
        index, token, lemma, _, tags = fields[:5]
        match = text.find(token, cursor)
        if match >= 0:
            cursor = match + len(token)
        if tags.split("+")[0] not in ("VV", "pvg"):
            continue
        stem = lemma.split("+")[0]
        if stem not in lookup:
            continue
        groups[path.stem] += 1
        for row in lookup[stem]:
            if row["deployment"] != "반영":
                continue
            if match < 0:
                raise ValueError((sid, token))
            start = len(text[:match].encode())
            expected = f"{start}-{start + len(token.encode())}"
            hits.append((path.name, sid, index, row["id"], row["whole"],
                         row["first"], token, expected))
print(groups, len(hits))
write_table(out, "file sid index id whole first token expected", hits)
