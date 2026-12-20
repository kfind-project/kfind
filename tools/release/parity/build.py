"""각 체크아웃의 공개 API와 동일한 대조 프로그램을 연결한다."""

import argparse
import json
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[3]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("probe", choices=("upgrade", "resume", "cost", "origins", "approval", "allocations"))
parser.add_argument("checkout", type=Path, nargs="?", default=root)
parser.add_argument("--output", type=Path)
args = parser.parse_args()
source = {
    "approval": Path(__file__).with_name("approval.rs"),
    "allocations": Path(__file__).with_name("cost.rs"),
    "origins": Path(__file__).with_name("origins.rs"),
    "cost": Path(__file__).with_name("cost.rs"),
    "upgrade": Path(__file__).with_name("upgrade.rs"),
    "resume": root / "tools/database/resume.rs",
}[args.probe]
# 기존 workspace의 serde_json을 사용해 각 버전의 잠금 파일을 보존한다.
build = subprocess.run(
    [
        "cargo", "build", "--release", "--locked", "--message-format=json",
        "-p", "kfind", "-p", "kfind-sqlite",
        "--features", "kfind/contextual-evidence,kfind/robust",
    ],
    cwd=args.checkout, stdout=subprocess.PIPE, check=True,
)
libs = {}
required = (("kfind_query", "kfind_data", "kfind_morph")
            if args.probe == "origins" else ("kfind", "serde_json"))
if args.probe == "approval":
    required = ("kfind", "kfind_query", "kfind_data", "kfind_morph")
for line in build.stdout.splitlines():
    message = json.loads(line)
    if message["reason"] == "compiler-message":
        print(message["message"]["rendered"])
    if message["reason"] != "compiler-artifact":
        continue
    name = message["target"]["name"]
    if name in required:
        path, = [Path(p) for p in message["filenames"] if p.endswith(".rlib")]
        libs[name] = path
dependency_dir, = {lib.parent for lib in libs.values() if lib.parent.name == "deps"}
output = args.output or args.checkout.resolve() / "target" / args.probe
output.parent.mkdir(exist_ok=True)
subprocess.run(
    [
        "rustc", "--edition", "2024", "-O", source.resolve(),
        *(["--cfg", "allocations"] if args.probe == "allocations" else []),
        "-L", f"dependency={dependency_dir}",
        *[arg for name in required for arg in ("--extern", f"{name}={libs[name]}")],
        "-o", output,
    ],
    check=True,
)
