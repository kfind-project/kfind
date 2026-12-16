import hashlib, json, platform, sys, sysconfig, tomllib
from pathlib import Path
from hatchling.builders.hooks.plugin.interface import BuildHookInterface
from hatchling.metadata.plugin.interface import MetadataHookInterface

ROOT = Path(__file__).resolve().parents[2]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"][
    "version"
]
PY_VERSION = VERSION.replace("-rc.", "rc")
TARGET = ROOT / "target"


class Metadata(MetadataHookInterface):
    def update(self, metadata):
        metadata["version"] = PY_VERSION


class Native(BuildHookInterface):
    def initialize(self, version, build_data):
        tag = sysconfig.get_platform().replace("-", "_").replace(".", "_")
        if sys.platform == "darwin":
            tag = "macosx_11_0_" + platform.machine()
        lib = {
            "darwin": "lib/libkfind_abi1.dylib",
            "linux": "lib/libkfind_abi1.so",
            "win32": "bin/kfind_abi1.dll",
        }[sys.platform]
        cli = "bin/kfind.exe" if sys.platform == "win32" else "bin/kfind"
        build_data.update(pure_python=False, tag="py3-none-" + tag)
        files = build_data["force_include"]
        for dest in (cli, lib):
            files[str(TARGET / "release" / Path(dest).name)] = "kfind/" + dest
        data = "kfind/share/kfind/"
        resources = {}
        for source, dest, key in [
            (TARGET / "full-pos/lexicon.bin", "lexicon.bin", "full-pos"),
            (
                TARGET / "component/morphology-component-compact.kfc",
                "morphology-component-compact.kfc",
                "morphology-component-compact",
            ),
            (
                ROOT / "data/enriched/predicates.tsv",
                "predicates.enriched.tsv",
                "enriched-predicates",
            ),
            (TARGET / "frames/krdict.kfpf", "krdict.kfpf", "predicate-frames"),
        ]:
            digest = hashlib.sha256(source.read_bytes()).hexdigest()
            if digest != (ROOT / f"data/generated/{key}.sha256").read_text().strip():
                raise ValueError(dest)
            resources[dest] = digest
            files[str(source)] = data + dest
        notices = [
            "LICENSE",
            "LICENSES.md",
            "data/enriched/NOTICE.md",
            "data/frames/NOTICE.md",
            "data/SOURCES.toml",
            "target/component/LICENSES/mecab-ko-dic-COPYING",
            "target/component/LICENSES/NIKL-derived-data-NOTICE.md",
        ]
        for path in notices:
            files[str(ROOT / path)] = data + path.removeprefix("target/component/")
        manifest = TARGET / "resources.json"
        manifest.write_text(
            json.dumps(
                dict(
                    version=VERSION,
                    sha256=resources,
                    licenses=[p.removeprefix("target/component/") for p in notices],
                ),
                sort_keys=True,
            )
        )
        files[str(manifest)] = data + manifest.name
        runtime = TARGET / "_version.py"
        runtime.write_text(
            f'product_version = "{VERSION}"\n__version__ = "{PY_VERSION}"\n'
        )
        files[str(runtime)] = "kfind/_version.py"
