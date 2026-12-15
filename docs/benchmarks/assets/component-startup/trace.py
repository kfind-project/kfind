"""계측 전용 CLI에서 실제 파일 열기, 조회, 범위 연장을 구분한다."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from measure import AUX, BROAD, ENV, HIT, MISS


def trace(binary, data, root):
    empty = root / "empty"
    empty.mkdir()
    files = root / "files"
    files.mkdir()
    for i in range(300):
        (files / f"{i}.txt").write_text(MISS)

    def run(query, text, directory=data, flags=BROAD, threads=1):
        path = root / "sample.txt"
        if isinstance(text, Path):
            path = text
        else:
            path.write_text(text)
        options = [] if directory is None else ["--data-dir", directory]
        result = subprocess.run(
            [binary, *flags, "--json", "--threads", str(threads), "--no-pager",
             *options, "--", query, path], capture_output=True, env=ENV, cwd=root)
        lines = result.stderr.decode().splitlines()
        counts = Counter(line.split()[0] for line in lines if line)
        lookups = Counter(line.split()[1] for line in lines if line.startswith("lookup "))
        anchors = [line for line in lines if line.startswith("anchors ")]
        print(query, flags, directory, threads, result.returncode,
              sha256(str(anchors).encode()).hexdigest(), counts, lookups)
        for line in lines:
            if not line.startswith(("candidate", "anchors", "hit")):
                print(line)
        if directory is not None:
            assert result.returncode in (0, 1), lines[-1]
        return counts, anchors, [json.loads(line) for line in result.stdout.splitlines()]

    for text in (HIT, MISS, files):
        loaded, anchors, rows = run("없다", text)
        skipped, bare, without = run("없다", text, empty)
        assert loaded["open"] == loaded["read"] == 1
        assert loaded["lookup"] == skipped["open"] == skipped["read"] == 0
        assert anchors == bare and rows == without
        if text == HIT:
            assert [r["spans"][0]["surface"] for r in rows] == ["없다", "없는"]
        else:
            assert not rows
    minimal, _, _ = run("없다", HIT, flags=["--resource-profile", "minimal", "--broad"])
    assert minimal["open"] == 0
    for flags in (["--literal"], ["--embedded", "--exact"]):
        assert run("없다", HIT, flags=flags)[0]["open"] == 0
    assert run('"없다"', HIT)[0]["open"] == 0
    run("없다", HIT, None)
    (root / "kfind").symlink_to(data, target_is_directory=True)
    ENV["XDG_DATA_HOME"] = str(root)
    automatic, _, rows = run("없다", HIT, None)
    assert automatic["open"] == 1 and len(rows) == 2
    ENV["KFIND_DATA_DIR"] = str(empty)
    assert run("없다", HIT, None)[0]["open"] == 0
    assert run("없다", HIT)[0]["open"] == 1
    del ENV["KFIND_DATA_DIR"]
    run("없다", HIT, flags=["--resource-profile", "standard"])
    run("이다", "친구이다.\n", flags=["--embedded"])
    for q, text in [("나", "난 나를 봤다."), ("이다", "의사야."), ("n:것", "할 겁니다."),
                    ("보다", AUX), ("보다", "봐 줬다."), ("보다", "봐사과")]:
        observed, with_data, rows = run(q, text)
        _, bare, without = run(q, text, empty)
        if q == "보다":
            assert with_data == bare
            if text == AUX:
                assert observed["lookup"] and rows != without
            else:
                assert not observed["lookup"] and rows == without
        else:
            assert with_data != bare
    for q, text in [("v:있다", "받을 수 있도록 안내한다. 잠시 거기에 있도록 해라."),
                    ("j:는", "같은 길을 걷는다. API는 응답한다.")]:
        counts, with_data, rows = run(q, text, flags=["--embedded"])
        _, bare, without = run(q, text, empty, flags=["--embedded"])
        assert counts["lookup"] and with_data == bare and rows != without
    counts, _, rows = run("j:는", "API는 응답한다.", flags=["--embedded"])
    assert counts["lookup"] and rows == run("j:는", "API는 응답한다.", empty, ["--embedded"])[2]
    for i in range(300):
        (files / f"{i}.txt").write_text(AUX)
    for threads in (1, 4):
        counts, _, rows = run("보다", files, threads=threads)
        assert counts["open"] == counts["read"] == 1
        assert len(rows) == 300 and all(r["spans"][0]["surface"] == "봐줬다" for r in rows)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        trace(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(tmp))
