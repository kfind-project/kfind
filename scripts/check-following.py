from collections import Counter
from pathlib import Path
import json,subprocess,sys
stats=Counter()
boundaries={f"ending.auxiliary-{v}" for v in "gopeuda gada oda stative-hada naeda boda jida".split()}
pref={"ending.past":"-었-","ending.honorific":"-시-","ending.future":"-겠-"}
for path in Path(sys.argv[2]).glob("*/*.jsonl"):
    rows=[json.loads(s) for s in path.read_text().splitlines() if "ending.auxiliary-" in s]
    if not rows:continue
    texts=list(dict.fromkeys(r["text"] for r in rows))
    args=["target/release/kfind","--raw","--threads","1","--json","--morphology","--data-dir",sys.argv[1],"v:"+path.stem]
    result=subprocess.run(args,input="\n".join(texts)+"\n",text=True,capture_output=True,check=True)
    tally=Counter(text for text,num in {(r["text"],r["line"]) for r in rows})
    actual=Counter()
    for line in result.stdout.splitlines():
        if "ending.auxiliary-" not in line: continue
        r=json.loads(line)
        actual[r["text"]]+=1
        weight=tally[r["text"]]
        for analysis in [r,*r.get("alternate_analyses",[])]:
            for span in analysis["spans"]:
                for o in span["origins"]:
                    rules=o["rules"]
                    for i,k in enumerate(rules):
                        if k not in boundaries:continue
                        v=o["morphology"]
                        assert "following-predicate" in v["coverage"]["reasons"]
                        assert v["prefinals"]==[pref[x] for x in rules[:i] if x in pref]
                        stats[k]+=weight
                        for item in v["following"]:
                            assert item["lemma"] in ("가다","오다","보다","지다","하다","내다")
                            assert item["form"]["range"]["end"] == span["token"]["end"]
                            stats["forms"]+=weight
                        if set(pref).intersection(rules[i+1:]):stats["after"]+=weight
                        break
    assert actual.keys()==tally.keys()
    assert sum(tally[t]*n for t,n in actual.items())==len(rows)
assert stats["after"] == 1725
assert sum(stats[key] for key in boundaries) == 8500
print(stats)
