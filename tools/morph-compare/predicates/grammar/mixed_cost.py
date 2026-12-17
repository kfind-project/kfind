"""macOS release CLI의 최초 출력, 경과 시간, RSS와 출력 크기를 교대 측정한다."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryFile
from time import perf_counter
from unicodedata import normalize

left, right, data, corpus, *selection = sys.argv[1:]
natural = "".join(s[9:]+"\n" for s in Path(corpus).read_text().splitlines() if s.startswith("# text = "))
cases = [
    ("general", "걷다", "길을 걸었다. 오늘은 바람이 불고 비가 내렸다.\n"*4000),
    ("natural", "가다", natural),
    ("ascii", "걷다", "no match\n"*16000),
    ("nfd", "걷다", normalize("NFD", "길을 걸었다.\n"*1000)),
    ("sparse", "뜯다", ("일반 문장입니다.\n"*99+"뜯으니\n")*40),
    ("dense", "뜯다", "뜯으니\n"*1000),
    ("rejected", "까다", "가까운 가까운 가까운 까다\n"*1500),
    ("long", "걷다", ("ᄀ"*8192+"\n")*20),
]


def measure(binary, lemma, flags, source):
    source.seek(0)
    start = perf_counter()
    p = subprocess.Popen([binary, "--raw", "--threads", "1", "--data-dir", data,
                          *flags, "v:"+lemma], stdin=source, stdout=subprocess.PIPE)
    first = p.stdout.read(1)
    delay = perf_counter()-start if first else None
    out = first+p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    elapsed = perf_counter()-start
    if p.returncode not in (0, 1):
        raise RuntimeError((lemma, p.returncode))
    return [elapsed, delay, usage.ru_maxrss, len(out), hashlib.sha256(out).hexdigest(), p.returncode]


for label, q, text in cases:
    if selection and label not in selection:
        continue
    with TemporaryFile() as f:
        f.write(text.encode())
        for flags in ([], ["--count"], ["--json"], ["--json", "--morphology"]):
            result = [[], []]
            for i in range(22):
                for j in ([0, 1] if i%2 else [1, 0]):
                    row = measure((left,right)[j], q, flags, f)
                    if i:
                        result[j].append(row)
            for group in result:
                assert all(r[3:] == group[0][3:] for r in group)
            if label not in ("sparse", "dense"):
                assert result[0][0][3:] == result[1][0][3:]
            print(json.dumps([label, flags, len(text.encode()), hashlib.sha256(text.encode()).hexdigest(),
                              result]), flush=True)
for size in (10, 100):
    if selection and "stream" not in selection:
        continue
    with TemporaryFile() as f:
        line = "걸었다\n".encode()
        chunk = line+b"x"*(1024**2-len(line)-1)+b"\n"
        for _ in range(size):
            f.write(chunk)
        for i in range(22):
            for binary in ((left,right) if i%2 else (right,left)):
                row = measure(binary,"걷다",[],f)
                if i:
                    print(json.dumps(["stream",size,binary,row]), flush=True)
