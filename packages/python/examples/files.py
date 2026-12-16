import subprocess, sys, json

with subprocess.Popen(
    [sys.executable, "-m", "kfind", "--json", *sys.argv[1:]], stdout=subprocess.PIPE
) as proc:
    assert proc.stdout
    for line in proc.stdout:
        print(json.loads(line))
    code = proc.wait()
    if code == 1:
        print("미일치")
    elif code:
        raise SystemExit(code)
