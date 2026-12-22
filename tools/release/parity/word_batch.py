"""원래 순서와 ID를 보존하며 질의별로 두 모드를 재생한다."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
from tempfile import NamedTemporaryFile


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def publish(path, data):
    with NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
    Path(tmp.name).replace(path)


def encode(obj):
    return (json.dumps(obj, ensure_ascii=False, separators=(",", ":")) + "\n").encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("resources", type=Path)
    parser.add_argument("input", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--derived", action="store_true")
    parser.add_argument("--individual", action="store_true")
    parser.add_argument("--queries", type=int, default=256, help="한 묶음의 고유 질의 수")
    args = parser.parse_args()
    if args.queries < 1:
        parser.error("묶음 크기는 양수여야 합니다")
    mode = "derived" if args.derived else "replay"
    command = [args.binary.resolve(), args.resources, mode]
    if args.individual:
        command.append("individual")
    files = ("lexicon.bin", "morphology-component-compact.kfc", "predicates.enriched.tsv", "krdict.kfpf")
    config = dict(binary=digest(args.binary), runner=digest(Path(__file__)),
                  resources={name: digest(args.resources / name) for name in files},
                  mode=mode, individual=args.individual, queries=args.queries, input=digest(args.input))
    root = args.directory / hashlib.sha256(encode(config)).hexdigest()
    root.mkdir(parents=True, exist_ok=True)
    publish(root / "config.json", encode(config))
    groups = {}
    with args.input.open("rb") as source:
        for i, line in enumerate(source):
            row = json.loads(line)
            groups.setdefault(row["query"], []).append((i, row))
    keys = list(groups)
    order = {}
    reused = 0
    for start in range(0, len(keys), args.queries):
        rows = [item for key in keys[start:start + args.queries] for item in groups[key]]
        payload = b"".join(encode(dict(row, index=i)) for i, row in rows)
        stamp = dict(input=hashlib.sha256(payload).hexdigest(), count=len(rows))
        state = root / f"{start}.json"
        out = root / f"{start}.jsonl"
        if out.exists() and state.exists() and json.loads(state.read_bytes()) == dict(
                stamp, status="complete", output=digest(out)):
            reused += 1
        else:
            publish(state, encode(dict(stamp, status="running")))
            result = subprocess.run(command, input=payload, stdout=subprocess.PIPE, check=True)
            lines = iter(result.stdout.splitlines())
            with NamedTemporaryFile(dir=root, delete=False) as tmp:
                for i, row in rows:
                    pair = [json.loads(next(lines)) for _ in range(2)]
                    if [r[:2] for r in pair] != [[i, False], [i, True]]:
                        raise ValueError(f"행 또는 모드 불일치 {i}")
                    tmp.write(encode([i, row, [r[2:] for r in pair]]))
                if next(lines, None) is not None:
                    raise ValueError("초과 응답")
            Path(tmp.name).replace(out)
            publish(state, encode(dict(stamp, status="complete", output=digest(out))))
        with out.open("rb") as stream:
            for i, _ in rows:
                order[i] = (out, stream.tell())
                stream.readline()
    # 입력 순서대로 되돌릴 때 큰 상세 결과는 디스크에 둔다.
    result = root / "result.jsonl"
    with NamedTemporaryFile(dir=root, delete=False) as tmp:
        current = None
        stream = None
        try:
            for i in range(len(order)):
                path, offset = order[i]
                if path != current:
                    if stream:
                        stream.close()
                    stream = path.open("rb")
                    current = path
                stream.seek(offset)
                tmp.write(stream.readline())
        finally:
            if stream:
                stream.close()
    Path(tmp.name).replace(result)
    print(result, len(order), len(keys), "재사용", reused, digest(result))


if __name__ == "__main__":
    main()
