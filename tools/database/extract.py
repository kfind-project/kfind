"""한국어 위키백과 일반 문서에서 고유 본문 또는 고유 줄을 추출한다."""
import bz2
import hashlib
import json
import re
import sys
import xml.etree.ElementTree as ET

mode, archive = sys.argv[1:]
if mode not in ("wiki_pages", "wiki_lines"):
    raise ValueError(mode)
seen = set()
size = 0
with bz2.open(archive) as source:
    for _, page in ET.iterparse(source):
        if not page.tag.endswith("}page"):
            continue
        if page.findtext("{*}ns") == "0" and page.find("{*}redirect") is None:
            raw = page.findtext("{*}revision/{*}text") or ""
            for body in raw.splitlines() if mode == "wiki_lines" else [raw]:
                if mode == "wiki_lines":
                    body = body.strip()
                    if len(body) < 50 or body[0] in "|!{#*:<=" or not re.search("[가-힣]", body):
                        continue
                data = body.encode()
                key = hashlib.sha256(data).digest()
                if not body or key in seen:
                    continue
                seen.add(key)
                size += len(data)
                print(json.dumps([len(seen), body]))
                if len(seen) == 1000000 or size >= 2**30:
                    print(len(seen), size, file=sys.stderr)
                    sys.exit()
        page.clear()
