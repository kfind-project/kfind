"""고정 입력의 두 모드에서 전체 UTF-8 범위와 컴파일 거절을 대조한다."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import subprocess


def collect(lines):
    rows = {}
    for index, precise, value in lines:
        key = index, precise
        if key in rows:
            raise ValueError(f"중복 {key}")
        rows[key] = value
    return rows


def compact(rows, start):
    def field(index):
        hits = rows[index, False]
        if hits != rows[index, True]:
            raise ValueError(f"모드 차이 {index}")
        return ",".join(f"{a}-{b}" for a, b in hits) or "∅"

    return "/".join(field(i) + ";" + field(i + 1) for i in range(start, start + 6, 2))


def check_cards(directory, rows):
    # Precise 검증 창을 일괄 확장하면 사라지는 32개 반환을 전체 범위로 대조한다.
    # 6,000개씩 자동·동사·형용사 질의이며 399의 형용사 지정은 손실이 없다.
    window_cases = {
        399: [[35, 44], [69, 78], [93, 99]],
        3946: [[54, 63], [96, 105], [122, 128]],
        3952: [[54, 63], [96, 105], [122, 128]],
        4002: [[115, 127], [152, 161]],
        4036: [[16, 25]],
        4275: [[40, 43], [72, 81]],
        4903: [[107, 116], [117, 123]],
        4907: [[94, 103]],
        4913: [[124, 127], [182, 191]],
        4921: [[119, 128]],
        4951: [[107, 116], [117, 123]],
    }
    for index, spans in window_cases.items():
        for offset in ((0, 6000) if index == 399 else (0, 6000, 12000)):
            if rows[index + offset, True] != spans:
                raise ValueError(f"Precise 검증 창 범위 차이 {index + offset}")
    for i in (4813, 10813):
        for mode in (False, True):
            if rows[i, mode] != [[98, 104], [111, 117]]:
                raise ValueError(f"즐겨찾기 {i} {mode}")
    reviews = directory / "reviews.jsonl"
    if not reviews.exists():
        print("보호군 미실행")
        return
    with reviews.open(encoding="utf-8") as source:
        protected = [i for i, r in enumerate(map(json.loads, source))
                     if r["original"]["review"] == "보호"]
    with (directory / "cards.jsonl").open(encoding="utf-8") as source:
        gold = {r["index"]: r["spans"] for r in map(json.loads, source)}
    for mode in (False, True):
        missed = [i for i in protected if not all(s in rows[i, mode] for s in gold[i])]
        print("보호", mode, len(protected), len(protected) - len(missed), missed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("upgrade")
    parser.add_argument("resources")
    parser.add_argument("profiles", nargs="*")
    parser.add_argument("--ledger", type=Path)
    args = parser.parse_args()
    data = args.input.read_bytes()
    # 표준 표본은 같은 번호에 양성·음성 질의가 함께 있으므로 원문 ID를 쓴다.
    if args.input.name == "standard.jsonl":
        data = b"".join(json.dumps(dict(r, index=r["id"])).encode() + b"\n"
                        for r in map(json.loads, data.splitlines()))

    def run(cmd):
        out = subprocess.check_output(cmd, input=data)
        return map(json.loads, out.splitlines())

    digest = hashlib.sha256()
    def rust():
        for row in run([args.upgrade, args.resources, "audit"]):
            index, precise, status, _, _, _, hits, _ = row
            if status not in ("complete", "RequiresMorphology"):
                raise ValueError(row)
            digest.update(json.dumps(row[:-1]).encode() + b"\n")
            yield index, precise, [hit[0] for hit in hits] if status == "complete" else status

    rows = collect(rust())
    expected = [(r["index"], mode) for r in map(json.loads, data.splitlines()) for mode in (False, True)]
    if list(rows) != expected:
        raise ValueError("입력과 실행 순서 불일치")
    print(args.input, len(rows), digest.hexdigest(), "거절",
          [k for k, v in rows.items() if v == "RequiresMorphology"])
    if args.ledger:
        with args.ledger.open(encoding="utf-8") as source:
            for r in csv.DictReader(source, delimiter="\t"):
                if compact(rows, int(r["ID"][1:])) != r["F"]:
                    raise ValueError(r["원천"])
    if args.input.name == "cards.jsonl":
        check_cards(args.input.parent, rows)
    for profile in args.profiles:
        node = collect(run(["node", Path(__file__).with_name("predicate_node.cjs"),
                            profile, args.resources, "verify"]))
        if node != rows:
            raise ValueError((profile, [k for k in rows.keys() | node.keys()
                                        if node.get(k) != rows.get(k)][:10]))
        print(profile, len(node), "일치")


if __name__ == "__main__":
    main()
