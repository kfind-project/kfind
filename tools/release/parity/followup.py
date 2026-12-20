"""고정 입력과 문법 대조군을 실행해 범위 차이와 진행 상태를 보존한다."""
from collections import Counter
import csv
import json
from pathlib import Path
import subprocess
import sys

GROUPS = {
    "G1": "만들다/만든/만든다/만들면 듣다/들어/들었다 들다/들어/들었다 따르다/따라서 받다/받으면 어떻다/어떤/어땠다 어떠하다/어떠한 보이다/보일 시키다/시켰던 걷다/걸으면 돕다/도우면 짓다/지으면 쓰다/썼던 흐르다/흘렀던",
    "G2": "드시다/드시겠어요/드셔/드셨다/드신다/드실까요 오다/오셨던 보시다/보셨다 계시다/계셨던 없다/없는 있다/있는 먹다/먹지_않았다 읽다/읽어야_한다 하다/하지_마라",
    "G3": "만들다/만들어진 만들어지다/만들어진 질다/진 지다/진 따라다니다/따라다녔다 들어올리다/들어올렸다 달려나가다/달려나갔다 붙여두다/붙여뒀다 보여주다/보여줬다 알려주다/알려줬다 부탁드리다/부탁드렸다",
    "G4": "학교/학교에서든지 친구/친구에게서든지 오늘/오늘까진 내일/내일부턴 먹다/먹고선 나오다/나와선 하다/할_수밖에 가다/갈_때까지 하다/하는_데도/하는데도 수/할_수밖에 때/갈_때까지 데/하는_데도",
    "D1": "와다/와다/와다는/와다를 오다/와/와서/왔다 v:와다/와다/완 따라다/배따라기/자진배따라기 따르다/배따라기/자진배따라기 따라다니다/따라다녔다 배따라기/배따라기를 자진배따라기/자진배따라기를",
}


def examples():
    for group, items in GROUPS.items():
        for token in items.split():
            query, *forms = token.split("/")
            for form in forms:
                text = form.replace("_", " ")
                left, _, right = text.partition(" ")
                if query in {"따라다", "따르다"} and text.endswith("배따라기"):
                    spans = []
                elif right and query in {"수", "때", "데"}:
                    spans = [[len(left.encode()) + 1, len(text.encode())]]
                else:
                    spans = [[0, len(left.encode())]]
                yield dict(index=f"{group}/{query}/{form}", query=query, text=text,
                           spans=spans, requires_morphology=query == "따라다")


def run(program, resources, path, rows):
    data = b"".join(json.dumps(r).encode() + b"\n" for r in rows)
    with path.open("xb") as f:
        subprocess.run([program, resources, "audit"], input=data, stdout=f, check=True)
    totals = Counter()
    with path.open() as f:
        for (r, precise), line in zip(((r, p) for r in rows for p in [False, True]), f, strict=True):
            i, mode, status, check, _, limited, matches, _ = json.loads(line)
            if (i, mode) != (r["index"], precise):
                raise ValueError(i)
            if "requires_morphology" in r:
                outcome = (("RequiresMorphology", None) if precise and r["requires_morphology"]
                           else ("complete", "complete"))
                if (status, check) != outcome or [h[0] for h in matches] != r["spans"]:
                    raise ValueError((i, mode, status, check, matches))
            totals[mode, status, check, limited] += 1
            if "spans" in r:
                expected = set(map(tuple, r["spans"]))
                actual = {tuple(hit[0]) for hit in matches}
                totals[mode, "TP"] += len(expected & actual)
                totals[mode, "FN"] += len(expected - actual)
                totals[mode, "FP"] += len(actual - expected)
                totals[mode, "TN"] += int(not actual and not expected)
    print(path, totals, flush=True)


if __name__ == "__main__":
    program, resources, inputs, out = map(Path, sys.argv[1:])
    out.mkdir()
    run(program, resources, out / "grammar", list(examples()))
    for group in ("standard", "ud", "cards", "compounds"):
        rows = list(map(json.loads, (inputs / (group + ".jsonl")).read_bytes().splitlines()))
        run(program, resources, out / group, rows)
