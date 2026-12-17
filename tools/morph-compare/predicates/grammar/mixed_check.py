"""독립 예문의 음절별 변형을 같은 모드의 NFC 원문과 비교한다."""
import argparse
import subprocess
from collections import Counter, defaultdict
from pathlib import Path
from unicodedata import normalize
from locations import boundaries, check, project, run, tokens
from mixed_cases import CASES, NEGATIVES, variants, WALK


def examples():
    for row in CASES.splitlines():
        q, yes, rival, no = row.split()
        yield q, yes, [(0, len(yes.encode()))]
        yield rival, no, []
    for row in NEGATIVES.splitlines():
        q, *texts = row.split()
        for text in texts:
            yield q, text.replace("_", " "), []
    for text in ["길을 걸었다", "돈을 걸었다", "돈을 걸다", "걷고 뛰지 않았다",
                 "😀𐐀 x́ 걸으셨다", "걸었다 걸었다", "ᄀ 걸었다 ᄃ", "팔을 걷어붙이고"]:
        yield "걷다", text, None
    yield "걷어붙이다", "팔을 걷어붙이고", None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("data")
    parser.add_argument("--mode", default="smart")
    parser.add_argument("--natural", type=Path)
    parser.add_argument("--trace", type=Path, help="기준 candidate_trace 실행 파일")
    opts = parser.parse_args()
    groups = defaultdict(list)
    for q, text, gold in examples():
        groups[q].append((text, gold))
    if opts.natural:
        lines = [s[9:] for s in opts.natural.read_text().splitlines() if s.startswith("# text = ")]
        groups["가다"].extend((s, None) for s in lines if "가" in s and normalize("NFC",s)==s)
    counts = Counter()
    failures = []
    for q, entries in groups.items():
        args = [opts.binary, "--raw", "--threads", "1", "--data-dir", opts.data,
                "--json", "--morphology", "v:"+q]
        if opts.mode != "smart":
            args.append("--"+opts.mode)
        refs = run(args, [s for s, _ in entries])
        for n, (text, gold) in enumerate(entries, 1):
            ref = refs.get(n, [[]])
            if text == "걸었다" and q == "걷다":
                check(text, WALK, (tuple(map(ord, text)), tokens(ref)[0]))
            counts["문장"] += 1
            if gold is not None:
                counts[bool(gold), tokens(ref)==gold] += 1
            if opts.trace and gold == [] and not tokens(ref):
                # 활용형은 원형과 표기가 다를 수 있어 모든 문자 시작점을 확인한다.
                for offset in range(len(text)):
                    trace = subprocess.check_output(
                        [opts.trace, opts.data, "v:"+q, text, str(len(text[:offset].encode())), "4096"],
                        text=True,
                    )
                    check((q, text), "truncated=false", trace.splitlines()[-1])
                    if "anchor=" in trace:
                        counts["앵커가 있는 음성"] += 1
                        counts["생성된 음성 후보"] += int("generated=true" in trace)
                        break
            texts = list(dict.fromkeys(variants(text)))
            rows = run(args, texts)
            for i, raw in enumerate(texts, 1):
                expected = project(ref, boundaries(text, raw), raw)
                actual = rows.get(i, [[]])
                counts["변형"] += 1
                if expected != actual:
                    failures.append((q, raw, tokens(expected), tokens(actual)))
    print(counts, len(failures), failures[:15])
    if opts.trace and counts["앵커가 있는 음성"] < 30:
        raise ValueError(("경쟁 입력 부족", counts))
    if opts.mode=="smart" and (counts[True,True]<30 or counts[False,True]<30):
        raise ValueError(("대조군 부족",counts))
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
