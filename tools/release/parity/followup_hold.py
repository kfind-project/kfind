"""원문을 재배포하지 않고 공개 Git blob에서 표본과 기대 바이트 범위를 복원한다."""
from pathlib import Path
import hashlib
import json
import re
import sys

SOURCES = """
kubernetes/website 2bd7ddded1acc0e9acbb963353d993c8c2bb1cef 20 설명하다/설명한다
microsoft/IoT-For-Beginners eedf44ca37b2207db6b005e5aa37603ccec5b302 58 이르다/이르기까지 이동하다/이동하는 다루다/다룹니다
microsoft/AI-For-Beginners 2627d3dbac3f25d960580566ef9ac05143aadb47 136 들어가다/들어가기 이해하다/이해하는 주다/주도록
microsoft/Data-Science-For-Beginners 210aeb71657397a38bd24802438c6e22cd4eb065 108 만들다/만들 선택하다/선택했습니다
microsoft/ML-For-Beginners a002a06a8e23dc5f8989132f0269fa7ee4efe4e5 52 적용하다/적용하며 여행하다/여행하세요
reactjs/ko.react.dev 97270479efeb0410a65cd67d580e92d39bef73cb 50 확인하다/확인해
vuejs-translations/docs-ko 150069e422a0ddcc225f3fbc1e38d1479c66458f 89 궁금하다/궁금한 있다/있을/있지만 걱정하다/걱정하지
mdn/translated-content 711f8802c487da6d6d3a8bfede28319c06a7a95d 9 소개하다/소개하고 설명하다/설명합니다
"""


def freeze(root):
    seen = set()
    for line in SOURCES.strip().splitlines():
        source, oid, index, *targets = line.split()
        raw = (root / (oid + ".md")).read_bytes()
        if hashlib.sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() != oid:
            raise ValueError(oid)
        text = re.split(r"(?<=[.!?])\s+", raw.decode().splitlines()[int(index)])[0]
        digest = hashlib.sha256(text.encode()).hexdigest()
        if digest in seen:
            raise ValueError(source)
        seen.add(digest)
        for target in targets:
            lemma, *forms = target.split("/")
            spans = []
            for form in forms:
                start = text.encode().index(form.encode())
                spans.append([start, start + len(form.encode())])
            yield dict(index=source + "/" + lemma, query=lemma, text=text, spans=spans, sha256=digest)


if __name__ == "__main__":
    root = Path(sys.argv[1])
    with (root / "sealed.jsonl").open("x") as f:
        for row in freeze(root):
            print(json.dumps(row, ensure_ascii=False), file=f)
    print(hashlib.sha256((root / "sealed.jsonl").read_bytes()).hexdigest())
