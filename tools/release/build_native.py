"""CLI와 ABI의 독립 기능 집합을 같은 소스와 도구 체인에서 빌드한다."""

import os
from pathlib import Path
import subprocess

home = Path.home()
paths = {
    home,
    Path(os.environ.get("CARGO_HOME", home / ".cargo")),
    Path(os.environ.get("RUSTUP_HOME", home / ".rustup")),
    Path.cwd(),
}
flags = [
    f"--remap-path-prefix={path}=." for path in sorted(paths, key=lambda p: len(str(p)))
]
env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
for package in (["kfind-cli", "--bin", "kfind"], ["kfind-capi"]):
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "-p", *package], env=env, check=True
    )
