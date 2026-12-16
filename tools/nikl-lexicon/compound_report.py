"""검토한 관계와 실제 반환을 구분해 집계한다."""
import sys
from collections import Counter
from pathlib import Path

from compound_mine import read
from compound_sources import write_table


def key(r):
    return tuple(r[k] for k in ("whole", "first", "link", "head"))


def supported(row):
    inputs = [row["whole"], row["whole"][:-1]+"고", *filter(None, row["past"].split(","))]
    return bool(row["past"]) and row["before"].split("/") == ["0-"+str(len(t.encode())) for t in inputs]


def decision(r, reviewed, gold):
    if key(r) in reviewed:
        item = reviewed[key(r)]
        if item["group"] == "1716":
            return "기존", "1716"
        if ((r["runtime"] != "True" and item["group"] != "Supplement")
                or not r["rules"] or not r["past"] or r["boundary"] != "True"):
            raise ValueError(key(r))
        return "채택", item["source"]+"/"+item["reason"]
    if key(r) in gold:
        if gold[key(r)]["expected"] == "-":
            return "기각", "동형 부분열/"+gold[key(r)]["source"]
        if supported(r):
            return "지원", "독립 검색 경로"
    if r["direct"]:
        return "보류", "어원과 현대 연결형 불일치"
    if not r["rules"]:
        return "보류", "단순 분절"
    if r["runtime"] != "True":
        return "보류", "전체 VV 미확인"
    if not r["past"]:
        return "보류", "후행 과거형 불일치"
    if int(r["alternatives"]) > 1:
        return "보류", "대안 분절"
    return "보류", "구성 검토 필요"


def report(out):
    rows = list(read(out/"returns.tsv"))
    reviewed = {(r["link"]+r["head"],r["first"],r["link"],r["head"]): r
                for r in read(Path("data/rules/compound-verbs.tsv"))}
    gold = {key(r):r for name in ("compound-gold.tsv", "compound-nouns.tsv")
            for r in read(Path("tools/morph-compare/predicates")/name)}
    if (reviewed.keys() | gold.keys()) - {key(r) for r in rows}:
        raise ValueError("검토 관계 누락")
    decisions = []
    for r in rows:
        r["status"],reason = decision(r,reviewed,gold)
        decisions.append((*key(r),r["status"],reason,r["alternatives"],supported(r)))
    write_table(out/"decisions.tsv","whole first link head status reason alternatives all_probes", decisions)
    lines = ["# 합성 동사 후보", "", "자료 | 관계 | 전체어 | 직접 | 규칙 | 관찰만 | 단독 | VV 없음 | 전부 일치 | 기존 | 채택 | 지원 | 보류 | 기각",
             "---|"*13+"---"]
    for name in ("krdict","stdict","opendict","mecab","전체","A","B","C"):
        subset = [r for r in rows if name in r["sources"].split(",") or name=="전체"
                  or name=="A" and r["direct"] or name=="B" and r["rules"]
                  or name=="C" and not (r["direct"] or r["rules"])]
        counts = Counter(r["status"] for r in subset)
        values = [name,len(subset),len({r["whole"] for r in subset}),
                  sum(bool(r["direct"]) and (name in r["direct"] or name in ("전체","A")) for r in subset),
                  sum(bool(r["rules"]) for r in subset),sum(not (r["direct"] or r["rules"]) for r in subset),
                  sum("," not in r["sources"] for r in subset),sum(r["runtime"]=="False" for r in subset),
                  sum(map(supported,subset)),*(counts[k] for k in "기존 채택 지원 보류 기각".split())]
        lines.append(" | ".join(map(str,values)))
    lines += ["", "## 규칙별 후보와 독립 관계 판정", ""]
    groups = Counter()
    for r in rows:
        rule = r["rules"].split(":")[-1].split("+")[0] if r["rules"] else "직접" if r["direct"] else "단순"
        groups[rule,r["status"]] += 1
    for (rule,status),count in sorted(groups.items()):
        lines.append(f"- {rule} {status} {count}")
    evaluation = list(read(out/"evaluation.tsv"))
    lines += ["","## 정확한 UTF-8 범위별 TP FP FN TN과 범위 오류", ""]
    for split in sorted({r["split"] for r in evaluation}):
        for version in ("before","after"):
            tp=fp=fn=tn=wrong=0
            for r in evaluation:
                if r["split"] != split:
                    continue
                actual, expected = r[version],r["expected"]
                tp += actual == expected != "-"
                tn += actual == expected == "-"
                fp += actual != "-" and actual != expected
                fn += expected != "-" and actual != expected
                wrong += actual != "-" and expected != "-" and actual != expected
            lines.append(f"- {split} {version} {tp} {fp} {fn} {tn} {wrong}")
    lines += ["", "측정 환경과 재현 절차는 docs/benchmarks/2026-12-16-compound-lexicon.md를 참조한다."]
    (out/"summary.md").write_text("\n".join(lines)+"\n")
    print("\n".join(lines[:12]+lines[-18:]))


if __name__ == "__main__":
    report(Path(sys.argv[1]))
