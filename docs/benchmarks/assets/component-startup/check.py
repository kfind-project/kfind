"""실제 배포 자료로 초기화 실패 시점과 전체 출력을 비교한다."""

from collections import Counter
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unicodedata

from measure import AUX, BROAD, ENV, HIT, MISS


KFC = "morphology-component-compact.kfc"


def compare(root, binaries, data):
    counts = Counter()

    def run(flags, query, source, directory=data, output=("--json",), paths=()):
        argv = [*flags, *output, "--no-pager", "--data-dir", directory, "--", query, *paths]
        results = []
        for binary in binaries:
            child = subprocess.run([binary, *argv], input=source.encode(),
                                   capture_output=True, env=ENV)
            results.append((child.returncode, child.stdout, child.stderr))
        assert results[0] == results[1], (argv, [str(r)[:350] for r in results])
        return results[0]

    for file in ("lexicon.bin", "predicates.enriched.tsv", "krdict.kfpf"):
        (root / file).symlink_to(data / file)
    target = root / KFC
    for damage in ("missing", "ok", "empty", "header", "tail", "size",
                   "version", "schema", "source", "permission"):
        if damage != "missing":
            shutil.copyfile(data / KFC, target)
            with target.open("r+b") as f:
                if damage in ("empty", "size"):
                    f.truncate(0 if damage == "empty" else 128 * 1024 * 1024 + 1)
                elif damage == "permission":
                    target.chmod(0)
                elif damage != "ok":
                    offset = dict(header=0, tail=-1, schema=8, version=48, source=16)[damage]
                    f.seek(offset, 2 if offset < 0 else 0)
                    byte = f.read(1)[0]
                    f.seek(-1, 1)
                    f.write(bytes([byte ^ 128]))
        for mode, flags, query in (
            ("optional", BROAD, "없다"),
            ("required", ["--embedded"], "이다"),
            ("minimal", ["--resource-profile", "minimal", "--broad"], "없다"),
            ("minimal-required", ["--resource-profile", "minimal"], "이다"),
            ("standard", ["--resource-profile", "standard", "--broad"], "없다"),
            ("full", ["--resource-profile", "full", "--broad"], "없다"),
            ("unused", ["--literal"], "없다"),
        ):
            fails = (mode == "minimal-required" or
                     (mode in ("required", "standard", "full") and damage != "ok") or
                     (mode == "optional" and damage not in ("missing", "ok")))
            for text in (HIT + "친구이다.\n", MISS):
                for output in ([], ["--json"], ["--explain", "query"]):
                    code, out, err = run(flags, query, text, root, output)
                    if fails:
                        assert code == 2 and not out and err, (damage, mode, code, err)
                    else:
                        assert code in (0, 1), (damage, mode, code, err)
                    counts[mode, code] += 1
        target.unlink(missing_ok=True)
    print(counts, flush=True)
    user = root / "user.toml"
    user.write_text('[[predicate]]\nlemma="없다"\npos="verb"\nalternation="Regular"\nreplace=true\n')
    text = (HIT + "😀 봐줬다. 봐 줬다. 봐버렸던 일. 봐. 먹어봤다. 걸어 갔다.\r\n"
            "뽑다 뽑았다 쏟다 쏟았다 씹다 씹었다 씻다 씻었다.\n"
            "받을 수 있도록 안내한다. 잠시 거기에 있도록 해라. 친구이다.\n"
            "난 널 봤다. 내가 할 거야. 학교에서 대학교로. 과일이 없다.\n")
    text += unicodedata.normalize("NFD", text)
    queries = ["없다", "adj:없다", "뽑다", "쏟다", "씹다", "씻다", "걷다", "먹다",
               "보다", "이다", "나", "n:것", "v:있다", "n:학교", '"없다"',
               "(없다 | 보다)", "n:과일 adj:없다", "((없다 | 걷다) | n:학교)"]
    for query in queries:
        for flags in [BROAD, ["--embedded"], ["--embedded", "--exact"],
                      ["--resource-profile", "standard", "--broad"],
                      ["--resource-profile", "full"]]:
            for output in (["--json"], ["--explain", "query"]):
                code, _, err = run(flags, query, text, data, output)
                assert code in (0, 1), (query, flags, err)
    for flags in (["--precise"], ["--fuzzy"], ["--fuzzy-recall"],
                  [*BROAD, "--user-lexicon", user], ["--relation", "0:1:subject"]):
        query = "n:과일 adj:없다" if "--relation" in flags else "없다"
        assert run(flags, query, text)[0] in (0, 1), flags
    for flags in (["--broad", "--fuzzy"], ["--embedded", "--resource-profile", "minimal"]):
        assert run(flags, "없다", text)[0] == 2
    for ext, flag, content in [("md", "--text", "**봐줬다**"), ("rs", "--comments", "// 봐줬다")]:
        file = root / ("sample." + ext)
        file.write_text(content + "\r\n" + unicodedata.normalize("NFD", content))
        assert run([*BROAD, flag], "보다", "", paths=[file])[0] == 0
    files = root / "files"
    files.mkdir()
    for i in range(100):
        (files / f"{i}.txt").write_text(AUX)
    for threads in ("1", "4"):
        code, out, _ = run([*BROAD, "--threads", threads, "--sort", "path"],
                           "보다", "", paths=[files])
        assert code == 0 and len(out.splitlines()) == 100
        assert all(json.loads(line)["spans"][0]["surface"] == "봐줬다" for line in out.splitlines())
    print("검색 결과와 계획 비교 완료")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Python 최적화 옵션을 끄고 실행하세요.")
    with TemporaryDirectory() as tmp:
        compare(Path(tmp), sys.argv[1:3], Path(sys.argv[3]).resolve())
