"""고정 판정표에서 개별 검토한 관계의 배포 입력을 검증한다."""
from pathlib import Path
from compound_population import TABLE, key, read, digest, write_table

APPROVALS = Path("data/rules/compound-reviewed.tsv")
RECLASSIFIED = Path("data/rules/compound-reclassified.tsv")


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
        for field in ("source_ids","first_id","head_id","support","alternative_analysis","classes","form_evidence","label",
                      "first_ids","head_ids","alternation","forms","main","pattern","rationale","deployment"):
            if a.get(field) != b.get(field):
                yield (*k, field, a.get(field,"-"), b.get(field,"-"))


def approved():
    by_id = {r["id"]:r for r in review_rows()}
    for item in read(APPROVALS):
        row = by_id.get(item["id"])
        if not row or signature(row) != item["sha256"] or key(row) != key(item):
            raise ValueError("검토 근거가 바뀌었습니다. " + item["whole"])
        yield entry(row)


def reclassified():
    rows = {}
    for name in ("reclassification", "additional"):
        for row in read(TABLE.parent / "reclass" / (name + ".tsv")):
            if row["id"] in rows:
                raise ValueError(row["id"])
            rows[row["id"]] = row
    for item in read(RECLASSIFIED):
        row = rows.pop(item["id"])
        if (signature(row) != item["sha256"] or key(item) != key(row)
                or row["label"] != "성립" or row["deployment"] != "반영"
                or "-" in (row["first_ids"],row["head_ids"],row["source_ids"])):
            raise ValueError("재분류 근거를 확인하세요. " + item["whole"])
        _, first, link, head = key(row)
        yield dict(first=first, link=link, head=head, alternation=row["alternation"],
                   group="Scoped" if row["group"] != "A" else "Reviewed",
                   source=row["source_ids"].split(",")[0], evidence=row["forms"],
                   reason=row["rationale"])
    if any(row["deployment"] == "반영" for row in rows.values()):
        raise ValueError("재분류 승인 누락")


def reassessed():
    root = TABLE.parent / "precision"
    old = {r["id"]: r for r in read(TABLE.parent / "reclass/reclassification.tsv")}
    approvals = {r["id"]:r for r in read(Path("data/rules/compound-reassessed.tsv"))}
    for n,(b,v) in enumerate(zip(read(root/"B.tsv"), read(root/"reading.tsv"), strict=True),1):
        row = old.pop(b["id"])
        if key(b) != key(row) or int(v["n"]) != n or not v["reason"].strip():
            raise ValueError(b)
        item = approvals.pop(b["id"],None)
        if item is None:
            continue
        w,f,l,h = key(row)
        if (item["sha256"] != signature(row) or item["whole"] != w or v["label"] != "성립"
                or "-" in (row["first_ids"],row["head_ids"],row["source_ids"])):
            raise ValueError(w)
        group = item["evidence"]
        if group not in {"Reviewed","Scoped","Pair"}:
            raise ValueError(group)
        source = row["source_ids"].split(",")[0]
        if group == "Pair":
            source += "+" + row["head_ids"]
        yield dict(first=f, link=l, head=h, alternation=row["alternation"],
                   group=group, source=source, evidence=row["forms"], reason=v["reason"])
    if approvals:
        raise ValueError(approvals)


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
