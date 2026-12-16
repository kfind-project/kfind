"""최초 판정과 예측을 가린 재검토 카드 추출."""
from pathlib import Path
import sys
from compound_population import rank, TABLE, read, write_table
from compound_cards import HEADER


def select(out):
    cards = {r["id"]:r for p in out.glob("*-[0-9][0-9].tsv") for r in read(p)}
    pred = {r["id"]:r for r in read(out/"prediction.tsv")}
    selected = set()
    for split in ("dev","sealed","missing"):
        for r in read(TABLE/(split+".tsv")):
            i = r["id"]
            card = cards[i]
            if (any(x in card["alternative"] for x in ("동형", "경계경쟁"))
                    or "ambiguous" in pred[i]["flags"] or "conflict" in pred[i]["flags"]
                    or (r["label"]=="성립") != (pred[i]["R4"]=="1")
                    or r["label"]=="불성립"):
                selected.add(i)
    remaining = sorted(set(cards)-selected, key=lambda i:rank("check/"+i))
    sample = remaining[:(len(remaining)+9)//10]
    print(len(selected),len(sample))
    write_table(out/"recheck.tsv",HEADER+" sample",
                ((*cards[i].values(),int(i in sample)) for i in selected.union(sample)))


if __name__=="__main__":
    select(Path(sys.argv[1]))
