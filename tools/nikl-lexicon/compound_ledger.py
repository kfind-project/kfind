"""원천 카드와 명시적인 자체 판정을 키로 결합한다."""
from collections import Counter
from pathlib import Path
import sys
from compound_population import TABLE, read, write_table, key
from compound_policy import VERSION


def unique(rows):
    result = {}
    for r in rows:
        if r["id"] in result:
            raise ValueError(r["id"])
        result[r["id"]] = r
    return result


def ledger(folder, out):
    pop = unique(read(TABLE/"population.tsv"))
    cards = unique(r for path in folder.glob("*-[0-9][0-9].tsv") for r in read(path))
    labels = unique(r for s in ("dev","sealed","missing") for r in read(TABLE/(s+".tsv")))
    second = unique(read(folder/"recheck.tsv"))
    changes = unique(read(TABLE/"revisions.tsv"))
    predictions = unique(read(folder/"prediction.tsv"))
    if not (pop.keys() == cards.keys() == labels.keys() and changes.keys() <= second.keys()):
        raise ValueError("모집단과 판정 키 불일치")
    groups = {False: [], True: []}
    for i, row in pop.items():
        c, label, pred = cards[i], labels[i], predictions[i]
        if not (key(row) == key(c) == key(label) and c["source_ids"] and label["rationale"]):
            raise ValueError(i)
        decision = changes.get(i,label)
        if decision["label"] == "성립" and "-" in (c["first_ids"],c["head_ids"],c["classes"]):
            raise ValueError(i)
        status = "재검토" if i in second else "1차"
        groups[row["split"]=="missing"].append((
            i,*key(row),row["offset"],row["split"],c["source_ids"],c["boundary"],
            c["first_ids"].split(",")[-1],c["head_ids"].split(",")[-1],c["support"],c["classes"],
            c["samples"],c["alternative"],decision.get("reason",label["rationale"]),
            decision["label"],status,label["label"],second.get(i,{}).get("sample","-"),
            VERSION,pred["prediction"],row["old96"]))
    for missing, entries in groups.items():
        if len(entries) != (98 if missing else 1335):
            raise ValueError(len(entries))
        print(missing,Counter(r[16] for r in entries), Counter(r[17] for r in entries))
        write_table(out/("missing-vv-98.tsv" if missing else "review-1335.tsv"),
                    "id whole first link head offset split source_ids boundary first_id head_id support classes "
                    "form_evidence alternative_analysis rationale label review_status initial random rule_version prediction existing", entries)


if __name__ == "__main__":
    ledger(*map(Path,sys.argv[1:]))
