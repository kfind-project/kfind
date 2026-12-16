"""정답표와 검색 결과를 읽지 않고 검토 우선순위를 예측한다."""
import sys
from pathlib import Path
from compound_population import flags, key, rank, read, write_table

VERSION = "R4.1"
CORE = {"link", "boundary", "inflection", "missing-vv"}


def predict(r, card):
    f = flags(r)
    aligned = not CORE.intersection(f)
    r2 = f <= {"composition"}
    link = r["link"]
    explicit = link.endswith(("아", "어", "여")) and link != r["first"][:-1]
    evidence = bool(card and card["first_ids"] != "-" and card["head_ids"] != "-"
                    and "," not in card["classes"] and "경계경쟁" not in card["alternative"])
    r3 = aligned and evidence and explicit and "동형" not in card["alternative"]
    r4 = r3 and link == r["first"][:-1] + link[-1] and "auxiliary" not in f
    return [not f, aligned, r2, r3, r4 or (not f and evidence)]


def run(general, out):
    cards = {r["id"]: r for p in out.glob("*-[0-9][0-9].tsv") for r in read(p)}
    results = []
    for r in read(general/"review.tsv"):
        ident = rank("/".join(key(r)))[:16]
        prediction = predict(r, cards.get(ident))
        results.append((ident, *map(int, prediction), r["flags"] or "-",
                        "승인" if prediction[-1] else "기각" if "link" in flags(r) else "검토"))
    write_table(out/"prediction.tsv", "id R0 R1 R2 R3 R4 flags prediction", results)


if __name__ == "__main__":
    run(*map(Path, sys.argv[1:]))
