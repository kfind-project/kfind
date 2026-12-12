"""Build and publish the Cargo packages for a checked-out kfind release."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib
from urllib.error import HTTPError
from urllib.request import urlopen

from release import REPOSITORY_ROOT, workspace_version


# Cargo handles the publish order from the workspace dependency graph.
PACKAGES = (
    "kfind-data", "kfind-morph", "kfind-query", "kfind-matcher",
    "kfind-search", "kfind", "kfind-cli",
)
INCLUDE = re.compile(r'(\binclude(?:_str|_bytes)?!\s*\(\s*")([^"]+)(")')


def stage_workspace(root: Path, destination: Path, version: str) -> None:
    manifest = (root / "Cargo.toml").read_text()
    manifest = re.sub(
        r"(?ms)^members = \[.*?^\]$",
        "members = [\n" + "".join(f'  "crates/{name}",\n' for name in PACKAGES) + "]",
        manifest,
        count=1,
    )
    for name in PACKAGES:
        manifest = manifest.replace(
            f'{name} = {{ path = "crates/{name}" }}',
            f'{name} = {{ path = "crates/{name}", version = "={version}" }}',
        )
    (destination / "Cargo.toml").write_text(manifest)
    shutil.copyfile(root / "Cargo.lock", destination / "Cargo.lock")
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True)

    for name in PACKAGES:
        source = root / "crates" / name
        package = destination / "crates" / name
        shutil.copytree(source, package)
        (package / "RELEASE-REVISION").write_text(revision)
        for filename in ("LICENSE", "LICENSES.md"):
            shutil.copyfile(root / filename, package / filename)

        def bundle_asset(included: Path) -> Path:
            bundled = package / included.relative_to(root)
            if bundled.exists():
                return bundled
            bundled.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(included, bundled)
            if included.suffix == ".rs":
                for match in INCLUDE.finditer(included.read_text()):
                    bundle_asset((included.parent / match[2]).resolve())
            return bundled

        def relocate_include(match: re.Match, path: Path) -> str:
            included = (path.parent / match[2]).resolve()
            if included.is_relative_to(source):
                return match[0]
            bundled = bundle_asset(included)
            packaged_path = package / path.relative_to(source)
            return match[1] + Path(os.path.relpath(bundled, packaged_path.parent)).as_posix() + match[3]

        for path in source.rglob("*.rs"):
            rewritten = INCLUDE.sub(lambda match: relocate_include(match, path), path.read_text())
            (package / path.relative_to(source)).write_text(rewritten)

        cargo_manifest = package / "Cargo.toml"
        metadata = cargo_manifest.read_text().replace('publish = false', 'publish = ["crates-io"]')
        if (package / "data").is_dir():
            for filename in (
                "data/enriched/NOTICE.md", "data/frames/NOTICE.md",
                "data/SOURCES.toml", "data/fixtures/README.md",
            ):
                notice = package / filename
                notice.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(root / filename, notice)
            metadata = metadata.replace('license.workspace = true', 'license-file = "LICENSES.md"')
        if "description" not in tomllib.loads(metadata)["package"]:
            metadata = metadata.replace(
                "[package]\n", f'[package]\ndescription = "Korean morphology search: {name}"\n', 1
            )
        cargo_manifest.write_text(metadata)


def cargo(destination: Path, command: str, packages: tuple[str, ...]) -> None:
    selection = [argument for name in packages for argument in ("--package", name)]
    subprocess.run(["cargo", command, "--all-features", *selection], cwd=destination, check=True)


def index_version(name: str, version: str) -> dict | None:
    url = f"https://index.crates.io/{name[:2]}/{name[2:4]}/{name}"
    try:
        with urlopen(url, timeout=30) as reply:
            entries = [json.loads(line) for line in reply]
    except HTTPError as error:
        if error.code == 404:
            return None
        raise
    return next((entry for entry in entries if entry["vers"] == version), None)


def publish(version: str, output: Path | None, upload: bool) -> None:
    root = REPOSITORY_ROOT
    if version != workspace_version(root):
        raise ValueError(f"{version} does not match Cargo.toml")
    with tempfile.TemporaryDirectory(prefix="kfind-cargo-release-") as directory:
        destination = Path(directory)
        stage_workspace(root, destination, version)
        cargo(destination, "package", PACKAGES)
        packages = destination / "target" / "package"
        pending = []
        for name in PACKAGES:
            archive = packages / f"{name}-{version}.crate"
            checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
            print(f"{checksum}  {archive.name}", flush=True)
            if output:
                shutil.copyfile(archive, output / archive.name)
            if upload:
                existing = index_version(name, version)
                if existing is None:
                    pending.append(name)
                elif existing["yanked"] or existing["cksum"] != checksum:
                    raise ValueError(f"Published {archive.name} has a different checksum or is yanked")
        if pending:
            cargo(destination, "publish", tuple(pending))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--publish", action="store_true")
    args = parser.parse_args()
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    publish(args.version, args.output, args.publish)


if __name__ == "__main__":
    main()
