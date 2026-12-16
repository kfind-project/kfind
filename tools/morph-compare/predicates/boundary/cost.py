"""일반 검색과 다른 분모인 경계 밀집 입력의 행 수, 반환 수, RSS와 시간을 보존한다."""
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

base, trial, data, runs = sys.argv[1:]
cases = [
    ("피동", "리다", "찔리고 풀리는 털리어서 리고"),
    ("인용", "팔리다", "팔리리라는 팔리는 팔렸다"),
    ("관형", "사다", "통계조사는 물건을 사는 사람"),
    ("연결", "말다", "높이려고만 떨고만 종이를 만 뒤"),
    ("장문", "집다", "집었다 집어" + "힣"*1000),
    ("밀집", "끌다", "끌어내렸다 끌어올렸다 끌어안았다 끌어모았다"),
    ("교정", "걷다", "걸어봣다 돈을 걸다 길을 걸었다"),
]
print("name mode sha256 round build ms rss count status digest")
with tempfile.TemporaryDirectory() as temp:
    path = Path(temp) / "input.txt"
    for name, q, line in cases:
        text = ((line + "\n") * (200 if name in ("교정", "장문") else 2000)).encode()
        path.write_bytes(text)
        for mode in ("--count", "--json"):
            for i in range(int(runs) + 1):
                for j in ([0,1] if i%2 == 0 else [1,0]):
                    cmd = ["/usr/bin/time","-l",[base,trial][j],"--raw","--threads","1",mode,"--data-dir",data]
                    if name == "교정":
                        cmd.append("--fuzzy")
                    start = time.perf_counter()
                    p = subprocess.run(cmd+["v:"+q,path], capture_output=True)
                    ms = 1000*(time.perf_counter()-start)
                    assert p.returncode in (0,1) or (p.returncode==2 and b": partial" in p.stderr), p.stderr
                    rss = int(re.search(rb"(\d+)\s+maximum resident set size",p.stderr)[1])
                    n = (sum(len(json.loads(s)["spans"]) for s in p.stdout.splitlines())
                         if mode == "--json" else int(p.stdout.split(b":")[-1] or 0))
                    if i:
                        print(name,mode,hashlib.sha256(text).hexdigest(),i,j,round(ms,3),rss,n,p.returncode,
                              hashlib.sha256(p.stdout).hexdigest(),flush=True)
