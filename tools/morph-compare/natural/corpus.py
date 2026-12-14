"""Reconstruct source units without distributing their text."""
import csv
import json
import re
import subprocess
import sys
import tarfile
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "python"))
from fetch_sources import fetch, sha256
from dataset import manifest_sources_by_name

ROOT = HERE.parents[2]
WORK = ROOT / "target"
SOURCES = json.loads((HERE / "sources.json").read_text())


def checked(path, url, digest):
    if not path.exists():
        fetch(url, digest, path)
    elif sha256(path) != digest:
        raise ValueError(f"checksum mismatch: {path}")
    return path


def historical():
    sys.path.insert(0, str(HERE.parent / "recovery"))
    from ksl_fixture import DIGESTS, REVISION, source_rows
    name = "ko_ksl-ud-train.conllu"
    checked(WORK / "corpora" / name,
            f"https://raw.githubusercontent.com/UniversalDependencies/UD_Korean-KSL/{REVISION}/{name}",
            DIGESTS["train"])
    yield from source_rows(WORK / "corpora", "train")[1].values()
    test = checked(WORK / "nsmc-test.tsv",
                   SOURCES["nsmc.tsv"]["url"].replace("ratings_train", "ratings_test"),
                   "8ac9f64052f11dbf6ae0acb5e038f03d90a76f0eda7820cfb3a92d02edfcebda")
    train = SOURCES["nsmc.tsv"]
    inventory = subprocess.run(
        ["node", HERE.parent / "competition/contextual-review-inventory.cjs", test,
         checked(WORK / "nsmc.tsv", train["url"], train["sha256"])],
        check=True, capture_output=True, text=True)
    for line in inventory.stdout.splitlines():
        yield json.loads(line)["text"]
    data = subprocess.check_output([WORK / "debug/regression-sources"])
    yield from data.decode().rstrip("\0").split("\0")
    manifest = json.loads((HERE.parent / "sources.json").read_text())
    for source in manifest_sources_by_name(manifest).values():
        for split in source["splits"].values():
            path = checked(WORK / "corpora" / split["data_file"],
                           split["data_url"], split["data_sha256"])
            with path.open() as lines:
                for line in lines:
                    if line.startswith("# text = "):
                        yield line[9:].strip()
    for file in sorted(HERE.parent.glob("*.jsonl")):
        for line in file.read_text().splitlines():
            row = json.loads(line)
            if row.get("text"):
                yield row["text"]
    for row in (HERE.parent / "recovery/independent-originals-genres.jsonl").read_text().splitlines():
        yield re.sub("[‹›]", "", json.loads(row)["marked"])


def canonical(text):
    return "".join(c for c in unicodedata.normalize("NFKC", text).casefold() if c.isalnum())


class Leakage:
    def __init__(self):
        self.units = {}
        self.postings = defaultdict(list)
        self.owners = {}
        self.counts = Counter()

    def claim(self, split, keys):
        for key in keys:
            if key and self.owners.setdefault(key, split) != split:
                raise ValueError(f"split leak: {key}")

    def insert(self, texts, history=False):
        versions = {canonical(text) for text in texts}
        pending = {}
        for key in versions:
            grams = set(zip(key, key[1:], key[2:], key[3:], key[4:]))
            if key in self.units:
                if history:
                    continue
                self.counts["duplicate"] += 1
                return False
            if not history and grams:
                common = Counter(other for gram in grams for other in self.postings[gram])
                if any(5 * n >= 4 * (len(grams) + self.units[other] - n)
                       for other, n in common.items()):
                    self.counts["similar"] += 1
                    return False
            pending[key] = grams
        for key, grams in pending.items():
            self.units[key] = len(grams)
            for gram in grams:
                self.postings[gram].append(key)
        return True


def technical(path):
    with tarfile.open(path, mode="r|gz") as archive:
        for entry in archive:
            name = entry.name.split("/", 1)[-1]
            if not (entry.isfile() and name.startswith("site/ko/")
                    and name.endswith((".md", ".ipynb"))):
                continue
            body = archive.extractfile(entry).read().decode()
            if name.endswith(".md"):
                lines = [(f"line/{i}", line, "markdown")
                         for i, line in enumerate(body.splitlines(), 1)]
            else:
                lines = []
                for i, cell in enumerate(json.loads(body)["cells"]):
                    for j, line in enumerate("".join(cell["source"]).splitlines()):
                        if cell["cell_type"] == "markdown":
                            lines.append((f"{i}/{j}", line, "markdown"))
                        elif cell["cell_type"] == "code" and line.lstrip().startswith("#"):
                            lines.append((f"{i}/{j}", line, "comment"))
                lines.sort(key=lambda item: item[2] != "comment")
            yield "technical", name, lines


def units(file):
    spec = SOURCES[file]
    path = checked(WORK / file, spec["url"], spec["sha256"])
    if file == "tf.tar.gz":
        yield from technical(path)
    elif file == "nsmc.tsv":
        with path.open() as stream:
            for row in csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE):
                yield "review", row["id"], [("document", row["document"], "raw")]
    else:
        genres = {"policy": "administration", "airbnb": "community", "wikipedia": "encyclopedia"}
        for row in json.loads(path.read_text()):
            if file == "ynat.json":
                yield "news", row["url"], [(row["guid"], row["title"], "raw")]
            elif row["genre"] in genres:
                yield genres[row["genre"]], row["guid"], [("premise", row["premise"], "raw")]
