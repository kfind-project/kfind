"""최종 wheel에서 공유 라이브러리와 사전을 추출해 독립 SDK를 구성한다."""

import hashlib, json, re, shutil, subprocess, sys, tarfile, tomllib, zipfile
from pathlib import Path


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build(directory):
    (wheel,) = directory.glob("*.whl")
    version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"][
        "version"
    ]
    target = (
        subprocess.check_output(["rustc", "-vV"], text=True)
        .split("host: ")[1]
        .splitlines()[0]
    )
    sdk = Path("target/sdk")
    sdk.mkdir(exist_ok=False)
    capi = Path("crates/kfind-capi")
    with zipfile.ZipFile(wheel) as z:
        for item in z.namelist():
            if item.endswith("/"):
                continue
            if item.startswith(("kfind/bin/", "kfind/lib/")):
                binary = z.read(item)
                for path in (Path.cwd(), Path.home()):
                    # crates/.../src 같은 상대 경로의 중간 성분과 절대 빌드 루트를 구별한다.
                    for prefix in {str(path), path.as_posix()}:
                        pattern = (
                            rb"(?<![\w./-])" + re.escape(prefix.encode()) + rb"[/\\]"
                        )
                        if re.search(pattern, binary):
                            raise ValueError(f"build path in {item}: {prefix}")
            if item.startswith(
                ("kfind/share/", "kfind/lib/", "kfind/bin/kfind_abi1.dll")
            ):
                dest = sdk / item.removeprefix("kfind/")
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(z.read(item))
                assert digest(dest) == hashlib.sha256(z.read(item)).hexdigest()
            elif ".libs/" in item:
                raise ValueError("unexpected bundled dependency " + item)
    if sys.platform == "win32":
        (sdk / "lib").mkdir()
        shutil.copyfile("target/release/kfind_abi1.dll.lib", sdk / "lib/kfind_abi1.lib")
        lib = sdk / "bin/kfind_abi1.dll"
        symbols = subprocess.check_output(["dumpbin", "/exports", lib], text=True)
    else:
        (lib,) = (sdk / "lib").glob("libkfind_abi1.*")
        lib.chmod(0o755)
        if sys.platform == "darwin":
            symbols = subprocess.check_output(["nm", "-gU", lib], text=True)
        else:
            symbols = subprocess.check_output(
                ["nm", "-D", "--defined-only", lib], text=True
            )
    expected = set(
        re.findall(
            r"KFIND_CALL (kfind_\w+)\(",
            Path("include/kfind.h").read_text(encoding="utf-8"),
        )
    )
    exported = {s for s in re.findall(r"\b_?(kfind_\w+)\b", symbols) if s != lib.stem}
    assert exported == expected, (exported - expected, expected - exported)
    for folder in ("schema", "examples"):
        shutil.copytree(
            capi / folder, sdk / folder, ignore=shutil.ignore_patterns("*.rs")
        )
    shutil.copytree("include", sdk / "include")
    shutil.copy(capi / "README.md", sdk)
    data = json.loads((sdk / "share/kfind/resources.json").read_text())
    assert data["version"] == version
    for name, sha in data["sha256"].items():
        assert digest(sdk / "share/kfind" / name) == sha
    for name in data["licenses"]:
        assert (sdk / "share/kfind" / name).stat().st_size > 0
    archive = directory / f"kfind-sdk-{version}-{target}.tar.gz"
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(sdk, arcname="kfind")
    for file in (archive, wheel):
        (directory / (file.name + ".sha256")).write_bytes(
            f"{digest(file)}  {file.name}\n".encode("ascii")
        )
    print(target, wheel.name, digest(wheel), archive.name, digest(archive))


if __name__ == "__main__":
    build(Path(sys.argv[1]))
