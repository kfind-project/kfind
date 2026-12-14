"""선택 설치용 문서 CLI를 패키징하고 설치한 파일로 검색한다."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import zipfile

from release import workspace_version


def output(*args):
    return subprocess.check_output(args, encoding="utf-8").strip()


def notices(archive, target):
    metadata = json.loads(output("cargo", "metadata", "--locked", "--format-version",
                                 "1", "--filter-platform", target))
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n["deps"] for n in metadata["resolve"]["nodes"]}
    pending = [p["id"] for p in packages.values() if p["name"] == "kfind-documents"]
    seen = set()
    while pending:
        key = pending.pop()
        if key in seen:
            continue
        seen.add(key)
        pending.extend(d["pkg"] for d in nodes[key]
                       if any(k["kind"] is None for k in d["dep_kinds"]))
        package = packages[key]
        if package["source"] is None:
            continue
        root = Path(package["manifest_path"]).parent
        for file in sorted(root.iterdir()):
            if file.name.upper().startswith(("LICENSE", "COPYING", "NOTICE")):
                archive.add(file, f"licenses/{root.name}/{file.name}")


def main():
    version = workspace_version()
    if os.getenv("VERSION") and os.environ["VERSION"] != version:
        raise ValueError("릴리스와 작업 공간의 버전이 다릅니다")
    target = next(line.split()[1] for line in output("rustc", "-vV").splitlines()
                  if line.startswith("host:"))
    binary = "kfind-documents" + (".exe" if os.name == "nt" else "")
    path = Path(f"dist/kfind-documents-{target}-{version}.tar.gz")
    path.parent.mkdir(exist_ok=True)
    with tarfile.open(path, "w:gz") as archive:
        archive.add(Path("target/release") / binary, f"bin/{binary}")
        for name in ("LICENSE", "LICENSES.md", "data/enriched/NOTICE.md"):
            archive.add(name)
        notices(archive, target)
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    path.with_suffix(".gz.sha256").write_bytes(f"{sha}  {path.name}\n".encode())
    with tempfile.TemporaryDirectory() as tmp:
        with tarfile.open(path) as archive:
            archive.extractall(tmp, filter="data")
        installed = Path(tmp) / "bin" / binary
        if output(installed, "--version") != f"kfind-documents {version}":
            raise ValueError("설치한 문서 CLI의 버전이 다릅니다")
        sample = Path(tmp) / "sample.hwpx"
        with zipfile.ZipFile(sample, "w") as doc:
            doc.writestr("mimetype", "application/hwp+zip")
            doc.writestr("Contents/content.hpf",
                         '<package><manifest><item id="s" href="Contents/section0.xml"/>'
                         '</manifest><spine><itemref idref="s"/></spine></package>')
            doc.writestr("Contents/section0.xml", "<sec><p><run><t>평가</t></run></p></sec>")
        match, end = map(json.loads, output(installed, "--literal", "평가", sample).splitlines())
        if match["matchedText"] != "평가" or not end["complete"]:
            raise ValueError("설치한 문서 CLI의 검색 결과가 다릅니다")
    print(path, path.stat().st_size, sha)


if __name__ == "__main__":
    main()
