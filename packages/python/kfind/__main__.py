"""패키지에 포함한 CLI를 실행한다."""

import os
import sys
from pathlib import Path


def main() -> int:
    """사용자 인자와 표준 스트림을 그대로 전달한다."""
    exe = (
        Path(__file__).resolve().parent
        / "bin"
        / ("kfind.exe" if os.name == "nt" else "kfind")
    )
    args = [str(exe), *sys.argv[1:]]
    if os.name != "nt":
        os.execv(exe, args)
    import subprocess

    with subprocess.Popen(args) as child:
        while True:
            try:
                return child.wait()
            except KeyboardInterrupt:
                # 같은 콘솔의 자식도 Ctrl+C를 수신한다.
                continue


if __name__ == "__main__":
    sys.exit(main())
