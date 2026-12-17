"""선택 설치용 문서 CLI를 패키징하고 설치한 파일로 검색한다."""

import hashlib
import json
import os
import platform
import shutil
from pathlib import Path
import subprocess
import tarfile
import tempfile
import zipfile

from release import workspace_version


def output(*args):
    return subprocess.check_output(args, encoding="utf-8").strip()


def verify_records(installed):
    # Windows 파일명에는 C0 문자를 쓸 수 없어 본문에만 넣는다.
    name = "검사🙂.hwpx" if os.name == "nt" else "검사\n\r\t\x1b🙂.hwpx"
    path = installed.parent / name
    with zipfile.ZipFile(path, "w") as doc:
        doc.writestr("mimetype", "application/hwp+zip")
        doc.writestr("Contents/content.hpf",
                     '<package><manifest><item id="s" href="Contents/section0.xml"/>'
                     '</manifest><spine><itemref idref="s"/></spine></package>')
        doc.writestr("Contents/section0.xml", "<sec><p><t>🙂a\n\tb</t></p></sec>")

    def run(expected, *flags):
        result = subprocess.run([installed, *flags, "--literal", "a", path], capture_output=True)
        if result.returncode != expected:
            raise ValueError((flags, result.returncode, result.stderr))
        diagnostic = expected == 2 and "--plain" in flags
        return (result.stderr if diagnostic else result.stdout).decode("utf-8")

    def plain(line):
        if not line.endswith("\n") or not line[:-1].isprintable():
            raise ValueError(repr(line))
        if os.name != "nt" and r"검사\n\r\t\u{001B}🙂" not in line:
            raise ValueError(repr(line))

    plain(run(0, "--plain"))
    plain(run(0, "--plain", "--count"))
    match, end = map(json.loads, run(0, "--json").splitlines())
    if (match["document"] != str(path) or end["document"] != str(path)
            or not end["complete"] or match["matchedText"] != "a"
            or match["match"]["span"] != {"start": 4, "end": 5}):
        raise ValueError((match, end))
    # 손상된 문서는 종료 코드 2와 한 줄 진단을 반환한다.
    path.write_bytes(b"%PDF-invalid")
    plain(run(2, "--plain"))
    error = json.loads(run(2, "--json"))
    if error["document"] != str(path) or error["complete"] or not error.get("error"):
        raise ValueError(error)
    print("HWPX plain/count/JSON, UTF-8 span, invalid input: OK")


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


def korean_pdf():
    # 글꼴에 의존하지 않도록 두 글리프의 유니코드 대응을 명시한다.
    cmap = b""" /CIDInit /ProcSet findresource begin
12 dict begin begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Sample def /CMapType 2 def
1 begincodespacerange <00> <FF> endcodespacerange
2 beginbfchar <41> <D3C9> <42> <AC00> endbfchar
endcmap CMapName currentdict /CMap defineresource pop end end"""

    def stream(data):
        return b"<< /Length %d >>\nstream\n%s\nendstream" % (len(data), data)

    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] "
        b"/Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 6 0 R >>",
        stream(b"BT /F1 12 Tf 20 180 Td (AB) Tj ET"),
        stream(cmap),
    ]
    pdf = b"%PDF-1.4\n"
    offsets = []
    for i, obj in enumerate(objects, 1):
        offsets.append(len(pdf))
        pdf += b"%d 0 obj\n%s\nendobj\n" % (i, obj)
    xref = b"xref\n0 7\n0000000000 65535 f \n"
    xref += b"".join(b"%010d 00000 n \n" % pos for pos in offsets)
    return pdf + xref + b"trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF" % len(pdf)


def verify_install(root, installed, sample):
    caller = root / ("kfind.exe" if os.name == "nt" else "kfind")
    shutil.copy2(Path("target/release") / caller.name, caller)
    scratch = root / "임시 경로"
    scratch.mkdir()
    env = {k: os.environ[k] for k in ("SystemRoot", "WINDIR") if k in os.environ}
    env.update(PATH=str(installed.parent), HOME=str(root), KFIND_DATA_DIR=str(scratch),
               TMPDIR=str(scratch), TEMP=str(scratch), TMP=str(scratch))
    docx = root / "문서 검사.docx"
    with zipfile.ZipFile(docx, "w") as doc:
        doc.writestr("[Content_Types].xml", '<Types><Override PartName="/word/body.xml" '
                     'ContentType="application/vnd.openxmlformats-officedocument.'
                     'wordprocessingml.document.main+xml"/></Types>')
        doc.writestr("_rels/.rels", '<Relationships><Relationship Type="http://schemas.'
                     'openxmlformats.org/officeDocument/2006/relationships/officeDocument" '
                     'Target="word/body.xml"/></Relationships>')
        doc.writestr("word/body.xml", "<document><p><r><t>평가</t></r></p></document>")
    pdf = root / "문서 검사.pdf"
    pdf.write_bytes(korean_pdf())

    def check(code, query, path, *options):
        cmd = [caller, "--documents", "--json", "--literal", *options, query, path]
        result = subprocess.run(cmd, cwd=root, env=env, capture_output=True)
        print(cmd, "expected", code, "actual", result.returncode, result.stdout, result.stderr)
        rows = list(map(json.loads, result.stdout.splitlines()))
        if result.returncode != code or not rows or any(scratch.iterdir()):
            raise ValueError("문서 검색 상태 또는 임시 경로 정리 오류")
        end = rows.pop()
        if end["complete"] != (code != 2) or (code == 2 and not end.get("error")):
            raise ValueError(end)
        if [r["matchedText"] for r in rows] != ([query] if code == 0 else []):
            raise ValueError(rows)
        return end

    for path in (sample, docx, pdf):
        check(0, "평가", path)
        check(1, "미적중", path)
    if check(2, "평가", sample, "--isolate", "--max-extract-bytes", "1")["error"] != "Limit":
        raise ValueError("추출 상한 진단 오류")
    pdf.write_bytes(b"%PDF-1.4\ninvalid")
    check(2, "평가", pdf, "--isolate")


def main():
    version = workspace_version()
    if os.getenv("VERSION") and os.environ["VERSION"] != version:
        raise ValueError("릴리스와 작업 공간의 버전이 다릅니다")
    target = next(line.split()[1] for line in output("rustc", "-vV").splitlines()
                  if line.startswith("host:"))
    binary = "kfind-documents" + (".exe" if os.name == "nt" else "")
    print(platform.platform(), platform.machine(), target, output("git", "log", "-1", "--format=%H %T"))
    cpu = {"amd64": "x86_64", "arm64": "aarch64"}.get(platform.machine().lower(), platform.machine().lower())
    if target.split("-")[0] != cpu:
        raise ValueError("실행 환경과 패키지 대상 CPU가 다릅니다")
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
        if path.with_suffix(".gz.sha256").read_text().split() != [
            hashlib.sha256(path.read_bytes()).hexdigest(), path.name
        ]:
            raise ValueError("패키지 체크섬 오류")
        with tarfile.open(path) as archive:
            print(archive.getnames())
            for name in (f"bin/{binary}", "LICENSE", "LICENSES.md", "data/enriched/NOTICE.md"):
                if not archive.getmember(name).isfile():
                    raise ValueError(name)
            archive.extractall(tmp, filter="data")
        installed = Path(tmp) / "bin" / binary
        if not os.access(installed, os.X_OK):
            raise PermissionError(installed)
        if output(installed, "--version") != f"kfind-documents {version}":
            raise ValueError("설치한 문서 CLI의 버전이 다릅니다")
        sample = Path(tmp) / "문서 검사.hwpx"
        with zipfile.ZipFile(sample, "w") as doc:
            doc.writestr("mimetype", "application/hwp+zip")
            doc.writestr("Contents/content.hpf",
                         '<package><manifest><item id="s" href="Contents/section0.xml"/>'
                         '</manifest><spine><itemref idref="s"/></spine></package>')
            doc.writestr("Contents/section0.xml", "<sec><p><run><t>평가</t></run></p></sec>")
        verify_records(installed)
        match, end = map(json.loads, output(installed, "--literal", "평가", sample).splitlines())
        if match["matchedText"] != "평가" or not end["complete"]:
            raise ValueError("설치한 문서 CLI의 검색 결과가 다릅니다")
        verify_install(Path(tmp), installed, sample)
    print(path, path.stat().st_size, sha)


if __name__ == "__main__":
    main()
