"""원장에 표시된 범위를 덮는 별도 질의의 실제 후보를 기록한다."""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys

binary, data, source, output = map(Path, sys.argv[1:])
rows = [json.loads(line) for line in source.read_text().splitlines()]
text = "".join(row["text"] + "\n" for row in rows)
for row in rows:
    row["competitors"] = {}
queries = (
    "이 사이 이름 모든 몸 몰래 모시다 기즈모 지다 가지다 가져오다 떨어지다 사라지다 "
    "벌어지다 부서지다 따지다 퍼지다 차질 줄짓다 어루만지다 매만지다 짓다 해지 "
    "헤어지다 무너지다 불거지다 터지다"
)
for query in queries.split():
    result = subprocess.run(
        [binary, "--data-dir", data, "--raw", "--json", query],
        input=text, text=True, capture_output=True,
    )
    assert result.returncode in (0, 1), (query, result.stderr)
    for line in result.stdout.splitlines():
        record = json.loads(line)
        row = rows[record["line"] - 1]
        for analysis in [record, *record.get("alternate_analyses", [])]:
            for span in analysis["spans"]:
                token = span["token"]
                if token["start"] <= int(row["a"]) and token["end"] >= int(row["b"]):
                    row["competitors"].setdefault(query, []).append(span)
print(Counter(q for row in rows for q in row["competitors"]))
print(Counter((row["surface"], o["fine_pos"]) for row in rows if row["surface"] == "이를"
              for span in row["competitors"].get("이", []) for o in span["origins"]
              if "particle.object" in o["rules"]))
with output.open("x") as stream:
    for row in rows:
        print(json.dumps(row, ensure_ascii=False), file=stream)
