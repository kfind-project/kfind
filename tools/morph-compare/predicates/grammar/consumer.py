"""같은 엔진과 준비된 질의를 쓰는 C와 Python의 준비 및 100회 검색 비용."""
import json
from pathlib import Path
import subprocess
import sys
from time import process_time_ns

if len(sys.argv) == 2:
    import kfind
    options = json.loads(sys.argv[1])
    start = process_time_ns()
    with kfind.Engine(resource_profile="minimal") as engine, engine.compile("v:걷다") as matcher:
        ready = process_time_ns()
        for _ in range(100):
            hit = matcher.search("길을 걸었다.", **options)
        end = process_time_ns()
        assert len(hit.matches) == 1
        print(json.dumps([(ready-start)/1e6,(end-ready)/1e6,len(json.dumps(hit.to_dict(),ensure_ascii=False).encode())]))
else:
    for key in ["details","morphology"]:
        opts = json.dumps({key:True})
        for i in range(22):
            for j in ([0,1] if i%2 else [1,0]):
                directory = Path(sys.argv[j+1])
                child = subprocess.run([directory/"c-cost",'{"resource_profile":"minimal"}',"100",opts],
                                       capture_output=True,check=True)
                origin = json.loads(child.stdout)["matches"][0]["details"]["primary"]["atoms"][0]["origins"][0]
                assert ("morphology" in origin)==(key=="morphology")
                native = [*map(float,child.stderr.split()),len(child.stdout)]
                python = json.loads(subprocess.check_output([directory/"env/bin/python",__file__,opts]))
                if i:
                    print(json.dumps([key,i,j,native,python]))
