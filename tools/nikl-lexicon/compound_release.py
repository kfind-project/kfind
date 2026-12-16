"""고정 판정표에서 개별 검토한 관계의 배포 입력을 검증한다."""
from pathlib import Path
from compound_population import TABLE, key, read, digest, write_table

APPROVALS = Path("data/rules/compound-reviewed.tsv")


def review_rows():
    for file in ("review-1335.tsv","missing-vv-98.tsv"):
        for row in read(TABLE/file):
            if row["label"] != "성립" or row["existing"] == "1":
                continue
            w,f,l,h = key(row)
            if (l+h != w or row["boundary"] != l+"-"+h or "-" in
                    (row["first_id"],row["head_id"],row["source_ids"],row["form_evidence"])):
                raise ValueError(w)
            yield row


def signature(row):
    return digest("\t".join(row.values()).encode())


def changes(old, new):
    left, right = ({key(r):r for r in read(path)} for path in (old,new))
    for k in sorted(left.keys() | right.keys()):
        a, b = left.get(k,{}), right.get(k,{})
        for field in ("source_ids","first_id","head_id","support","alternative_analysis","classes","form_evidence","label"):
            if a.get(field) != b.get(field):
                yield (*k, field, a.get(field,"-"), b.get(field,"-"))


def approved():
    by_id = {r["id"]:r for r in review_rows()}
    for item in read(APPROVALS):
        row = by_id.get(item["id"])
        if not row or signature(row) != item["sha256"] or key(row) != key(item):
            raise ValueError("검토 근거가 바뀌었습니다. " + item["whole"])
        yield entry(row)


def entry(row):
    w,f,l,h = key(row)
    alt = row["classes"]
    if alt == "inferred":
        alt = "Ha" if w.endswith("하다") else "Regular"
    group = "Reviewed"
    source = row["source_ids"].split(",")[0]
    if row["split"] == "missing":
        kr = next(s for s in row["support"].split(",") if s.startswith("krdict:"))
        source += "+"+kr
        group = "ReviewedSupplement"
    return dict(first=f, link=l, head=h, group=group, source=source,
                alternation="Regular" if alt.startswith("Regular") else alt,
                reason=row["rationale"], evidence=row["form_evidence"])


if __name__ == "__main__":
    import sys
    old, new, output = map(Path, sys.argv[1:])
    write_table(output, "whole first link head field before after", changes(old,new))
