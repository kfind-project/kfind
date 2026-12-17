"""고정 원문 변형의 반환, 원문 좌표와 5바이트 전송을 별도로 검사한다."""
from ast import literal_eval
from collections import Counter, defaultdict
import json
from pathlib import Path
import subprocess
import sys
from unicodedata import normalize
from freeze import read

binary, data, fixture = sys.argv[1:]
groups = defaultdict(list)
for item in read(Path(fixture)):
    groups[item["query"]].append(item)
counts = Counter()
for lemma, items in groups.items():
    args = [binary, "--raw", "--threads", "1", "--data-dir", data, "--json", "--morphology", "v:"+lemma]
    body = "".join(r["input"]+"\n" for r in items).encode()
    normal = subprocess.run(args, input=body, capture_output=True)
    assert normal.returncode in (0, 1), normal.stderr
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
        for i in range(0, len(body), 5):
            p.stdin.write(body[i:i+5])
            p.stdin.flush()
        out, err = p.communicate()
        assert (out, err, p.returncode) == (normal.stdout, normal.stderr, normal.returncode)
    hits = {h["line"]:h["spans"] for h in map(json.loads, out.splitlines())}
    for n, item in enumerate(items, 1):
        raw = item["input"].encode()
        spans = hits.get(n, [])
        actual = [(s["token"]["start"],s["token"]["end"]) for s in spans]
        expected = literal_eval(item["expected"])
        located = False
        for s,(a,b) in zip(spans,actual,strict=True):
            for o in s["origins"]:
                c = o["morphology"]["coordinates"]
                for point in [*c["prefinals"],c["ending"]]:
                    if not point or point["status"]=="unavailable":
                        continue
                    r = point["range"]
                    start,end = r["start"],r["end"]
                    assert a<=start<end<=b
                    for cut in (start,end):
                        assert normalize("NFC",raw[:cut].decode())+normalize("NFC",raw[cut:].decode())==normalize("NFC",raw.decode())
                    located = True
        counts[item["norm"],actual==expected,bool(actual),located] += 1
assert sum(counts.values())==732
print(counts)
