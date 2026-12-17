"""배포 아카이브와 격리된 Python 환경을 실행한다."""

import json, os, shutil, subprocess, sys, tarfile, tempfile
from pathlib import Path

root = Path.cwd()


def call(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def consumers(tmp):
    (archive,) = Path("dist").glob("*.tar.gz")
    with tarfile.open(archive) as tar:
        tar.extractall(tmp, filter="data")
    sdk = tmp / "kfind"
    config = json.dumps({"data_dir": str(sdk / "share/kfind")})
    expected = json.loads(Path("crates/kfind-capi/fixtures/search.json").read_text())

    def check(args):
        assert (
            json.loads(call(*args, config, cwd=sdk, stdout=subprocess.PIPE).stdout)
            == expected
        )

    builds = [
        (False, Path("include"), Path("examples/count.c")),
        (False, Path("include"), Path("examples/search.c")),
        (True, Path("include"), Path("examples/search.c")),
    ]
    previous = root / "target/previous"
    if previous.exists():
        builds.append(
            (
                False,
                previous / "include",
                previous / "crates/kfind-capi/examples/search.c",
            )
        )
    for cpp, include, source in builds:
        if os.name == "nt":
            call(
                "cl",
                "/utf-8",
                "/TP" if cpp else "/TC",
                "/std:c++17" if cpp else "/std:c11",
                f"/I{include}",
                source,
                "/Fe:bin/test.exe",
                "/link",
                "lib/kfind_abi1.lib",
                cwd=sdk,
            )
            executable = str(sdk / "bin/test.exe")
        else:
            call(
                *(["c++", "-x", "c++", "-std=c++17"] if cpp else ["cc", "-std=c11"]),
                f"-I{include}",
                source,
                "-Llib",
                "-lkfind_abi1",
                f"-Wl,-rpath,{sdk}/lib",
                "-o",
                "test",
                cwd=sdk,
            )
            executable = "./test"
        if source.name == "count.c":
            call(executable, config, cwd=sdk)
        else:
            check([executable])
    if sys.platform == "linux":
        os.environ["LD_LIBRARY_PATH"] = str(sdk / "lib")
        check(["go", "run", "examples/search.go"])
        call(
            "valgrind",
            "--leak-check=full",
            "--errors-for-leak-kinds=definite,indirect",
            "--error-exitcode=1",
            "./test",
            config,
            "100",
            cwd=sdk,
        )
    call(
        "cargo",
        "run",
        "--release",
        "--locked",
        "-p",
        "kfind-capi",
        "--example",
        "reference",
        "--",
        sdk / "share/kfind",
    )


def install(tmp):
    env = tmp / "한 글"
    call(sys.executable, "-m", "venv", env)
    python = env / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    pip = [python, "-m", "pip"]
    args = ["install", "--no-index", "--find-links", root / "dist", "kfind"]
    call(*pip, *args, cwd=tmp)
    fake = tmp / "fake"
    fake.mkdir()
    shutil.copy(sys.executable, fake / ("kfind.exe" if os.name == "nt" else "kfind"))
    clean = {
        **os.environ,
        "PATH": str(fake),
        "PYTHONDONTWRITEBYTECODE": "1",
        "PYTHONUTF8": "1",
    }
    package = Path(
        subprocess.check_output(
            [
                python,
                "-c",
                "import kfind,pathlib;print(pathlib.Path(kfind.__file__).parent)",
            ],
            text=True,
            cwd=tmp,
            env=clean,
            encoding="utf-8",
        ).strip()
    )
    if os.name != "nt":
        call("chmod", "-R", "a-w", package)
    try:
        for script in ("examples/search.py", "tests/installed.py"):
            call(python, root / "packages/python" / script, cwd=tmp, env=clean)
        call(
            python,
            root / "packages/python/examples/files.py",
            "--literal",
            "길",
            cwd=tmp,
            env=clean,
            input="길\n".encode(),
        )
    finally:
        if os.name != "nt":
            call("chmod", "-R", "u+w", package)
    call(*pip, *args, "--force-reinstall", cwd=tmp)
    call(*pip, "uninstall", "-y", "kfind", cwd=tmp)
    assert not package.exists()


with tempfile.TemporaryDirectory() as d:
    if "sdk" in sys.argv:
        consumers(Path(d))
    else:
        install(Path(d))
