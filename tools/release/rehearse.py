"""현재 커밋의 별도 체크아웃에서 버전 변경과 잠금 복구를 검사한다."""

from pathlib import Path
import subprocess
import sys
import tempfile

from release import LOCKFILE_MANIFESTS, REPOSITORY_ROOT, workspace_version


def rehearse(root: Path, target: str) -> None:
    def run(*args: str, capture: bool = False) -> bytes:
        return subprocess.run(args, cwd=root, check=True, capture_output=capture).stdout

    tool = (sys.executable, "tools/release/release.py")
    if target == workspace_version(root):
        raise ValueError("현재 버전과 다른 버전을 지정하세요")
    run(*tool, "set-version", target)
    expected = run("git", "diff", "--no-ext-diff", capture=True)
    run("git", "diff", "--stat")
    run(*tool, "set-version", target)
    if expected != run("git", "diff", "--no-ext-diff", capture=True):
        raise RuntimeError("반복 실행에서 파일이 달라졌습니다")
    run(*tool, "check-locks")
    # 이전 잠금을 남긴 하위 예제의 경로와 복구 안내까지 확인한다.
    manifest = "tools/postgres/async/Cargo.toml"
    run("git", "restore", "--", str(Path(manifest).with_name("Cargo.lock")))
    failure = subprocess.run([*tool, "check-locks"], cwd=root, capture_output=True, text=True)
    if not failure.returncode or manifest not in failure.stderr or "set-version" not in failure.stderr:
        raise RuntimeError(failure.stderr)
    print(failure.stderr)
    run(*tool, "set-version", target)
    run(*tool, "check-locks")
    if expected != run("git", "diff", "--no-ext-diff", capture=True):
        raise RuntimeError("복구 후 변경 목록이 다릅니다")
    for path in LOCKFILE_MANIFESTS:
        run("cargo", "build", "--locked", "--workspace", "--manifest-path", str(path),
            "--target-dir", str(REPOSITORY_ROOT / "target" / "rehearsal"))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        checkout = Path(folder) / "checkout"
        git = ("git", "-C", str(REPOSITORY_ROOT), "worktree")
        subprocess.run([*git, "add", "--detach", checkout, "HEAD"], check=True)
        try:
            rehearse(checkout, sys.argv[1])
        finally:
            subprocess.run([*git, "remove", "--force", checkout], check=True)
