"""다섯 쌍의 최종 산출물을 수집하고 기존 게시 파일과 대조한다."""

import hashlib, json, re, shutil, sys, tarfile, zipfile
from time import sleep
from pathlib import Path
from urllib.request import urlopen
from urllib.error import HTTPError
from release import parse_version, workspace_version

targets = {
    "aarch64-apple-darwin": "macosx_11_0_arm64",
    "x86_64-apple-darwin": "macosx_11_0_x86_64",
    "x86_64-pc-windows-msvc": "win_amd64",
    "x86_64-unknown-linux-gnu": r"manylinux_2_\d+_x86_64",
    "aarch64-unknown-linux-gnu": r"manylinux_2_\d+_aarch64",
}


def version_info(version):
    major, minor, patch, rc = parse_version(version)
    return (major, minor, patch) >= (2, 4, 0), version.replace("-rc.", "rc"), rc is None


def sha(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def collect(root, revision, version):
    assert workspace_version() == version and re.fullmatch("[a-f0-9]{40}", revision)
    _, py, _ = version_info(version)
    output = Path("verified")
    output.mkdir()
    assets = Path("assets")
    assets.mkdir()
    files = {}
    resources = None
    for target, tag in targets.items():
        folder = root / ("stage-" + target)
        (wheel,) = folder.glob("*.whl")
        (sdk,) = folder.glob("*.tar.gz")
        assert sdk.name == f"kfind-sdk-{version}-{target}.tar.gz"
        assert re.fullmatch(
            r"kfind-" + re.escape(py) + r"-py3-none-" + tag + r"\.whl", wheel.name
        )
        assert wheel.stat().st_size <= 100 * 1024**2
        with zipfile.ZipFile(wheel) as z, tarfile.open(sdk) as t:
            metadata = z.read(f"kfind-{py}.dist-info/WHEEL").decode()
            assert (
                "Root-Is-Purelib: false" in metadata
                and f"Tag: {wheel.name[:-4].split('-', 2)[2]}" in metadata
            )
            data = json.loads(z.read("kfind/share/kfind/resources.json"))
            assert data["version"] == version and resources in (None, data)
            resources = data
            for name in z.namelist():
                if not name.endswith("/") and (
                    name.startswith(("kfind/lib/", "kfind/share/"))
                    or name.endswith(".dll")
                ):
                    assert t.extractfile(name).read() == z.read(name)
        for item in (wheel, sdk):
            checksum = folder / (item.name + ".sha256")
            digest = sha(item)
            assert checksum.read_bytes() == f"{digest}  {item.name}\n".encode(
                "ascii"
            ), checksum
            assert item.name not in files
            files[item.name] = dict(
                sha256=digest, size=item.stat().st_size, target=target
            )
            shutil.copy(item, output if item == wheel else assets)
            shutil.copy(checksum, assets)
    assert (
        len(list(root.rglob("*.whl")))
        == len(targets)
        == len(list(root.rglob("*.tar.gz")))
    )
    manifest = dict(
        version=version,
        python_version=py,
        source=revision,
        abi=1,
        resources=resources,
        targets=list(targets),
        files=files,
    )
    (assets / "native-manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n"
    )
    shutil.copy(assets / "native-manifest.json", output)


def missing(expected, actual):
    for name, digest in actual.items():
        if expected.get(name) != digest:
            raise ValueError(f"unexpected file or digest: {name}")
    return sorted(expected.keys() - actual.keys())


def published_wheels(version):
    try:
        with urlopen(f"https://pypi.org/pypi/kfind/{version}/json", timeout=30) as response:
            return {
                x["filename"]: x["digests"]["sha256"]
                for x in json.load(response)["urls"]
            }
    except HTTPError as e:
        if e.code != 404:
            raise
        e.close()
        return {}


def pending_wheels(version, expected, complete):
    # Only the post-upload check waits for the index. Never repeat an upload.
    for attempt in range(31):
        todo = missing(expected, published_wheels(version))
        if not complete or not todo:
            return todo
        if attempt < 30:
            print(f"PyPI {version} 반영 대기 중 (남은 파일 {len(todo)}개)", flush=True)
            sleep(30)
    raise ValueError(f"PyPI {version} missing wheels: {todo}")


def verify(folder, revision, version, complete):
    m = json.loads((folder / "native-manifest.json").read_text())
    assert m["source"] == revision and m["version"] == version and m["abi"] == 1
    expected = {
        name: v["sha256"] for name, v in m["files"].items() if name.endswith(".whl")
    }
    assert len(expected) == len(targets)
    assert {p.name: sha(p) for p in folder.glob("*.whl")} == expected
    todo = pending_wheels(m["python_version"], expected, complete)
    if not complete:
        Path("pending").mkdir()
        for name in todo:
            shutil.copy(folder / name, "pending")
        print(len(todo))


if __name__ == "__main__":
    action, folder, revision, version = sys.argv[1:]
    if action == "collect":
        collect(Path(folder), revision, version)
    elif action in ("pending", "complete"):
        verify(Path(folder), revision, version, action == "complete")
    else:
        raise ValueError(action)
