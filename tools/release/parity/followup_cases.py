"""검증 전 고정한 핵심 활용, 표기 변형과 대조 입력을 생성한다."""
import json
from pathlib import Path
import sys
from unicodedata import normalize

CASES = """가다 가잖아요 갔다
듣다 듣잖아 들었다
걷다 걷잖아 걸었다
만들다 만들잖아 만든다
좋다 좋잖아요 좋다
먹다 먹으시잖아 먹으셨다
먹다 먹겠잖아요 먹겠다
계시다 계세요 계셨다
돌아가시다 돌아가세요 돌아가셨다
가다 가시고서도 가시고서
먹다 먹고서도 먹고서
읽다 읽고서도 읽고서
되다 되잖아요 되었다
나오다 나오셔 나오시고
나오다 나오시어 나오셨어
가다 가셔 가셨어
먹다 먹으셔 먹으셨다
듣다 들으셔 들으셨다
좋다 좋으셔 좋으시다"""


def write(directory, name, rows):
    with (directory / (name + ".jsonl")).open("x") as f:
        for i, row in enumerate(rows):
            print(json.dumps(dict(index=i, **row), ensure_ascii=False), file=f)


def cohorts(directory):
    pairs = [line.split() for line in CASES.splitlines()]
    for i, name in [(1, "newgroup"), (2, "controls")]:
        write(directory, name, (dict(query=row[0], text="😀 " + row[i] + ".")
                                for row in pairs for _ in range(20)))
    write(directory, "variants", (dict(query=q, text="😀 " + variant + ".😀",
                                        spans=[[5, 5 + len(variant.encode())]])
                                  for q, word, _ in pairs
                                  for variant in [word, normalize("NFD", word),
                                                  word[0] + normalize("NFD", word[1:])]))
    tags = dict(noun="n:", verb="v:", adjective="adj:", adverb="adv:", numeral="num:")
    with Path("tools/morph-compare/hard-negatives.jsonl").open() as f:
        write(directory, "negative", (dict(query=tags[r["pos"]] + r["query"],
                                           text=r["text"], spans=[]) for r in map(json.loads, f)))
    write(directory, "mix", (dict(query=q, text=t)
                             for q in ["v:걷다", "아파다 | v:걷다", "v:걷다 | 아파다"]
                             for t in ["길을 걸었다.", "길을 걷고 또 걸었다.", "길을 본다.", "아파다"]
                             for _ in range(20)))


if __name__ == "__main__":
    cohorts(Path(sys.argv[1]))
