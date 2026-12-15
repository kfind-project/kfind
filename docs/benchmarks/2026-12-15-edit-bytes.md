# 기술 문서의 바이트 단위 치환

5ac8a8dca의 [고정 과제](2026-12-15-operations.md)와 a244a38de의 기계적 재생을
macOS arm64, Python 3.13에서 대조했다. 원본 9개는 sources.json의 SHA-256과 일치했다.
보존된 A·B 사본에서 각각 D4–D6만 일치했다. 나머지 10개는 기대 결과 끝에
LF 하나가 더 있었다. 과거 외부 편집 도구의 실행은 보존된 산출물로 검증했다.

검색 결과 행에 [지정 치환](2026-12-15-integrated.md#과제의-수정-검증)을 적용한
새 사본은 A와 B 모두 13/13에서 전체 파일이 일치했다. 독립 모델 수행은 0건이다.
기존 코드 패치 8개도 원본 실패와 변경 후 성공을 재현했다.

```sh
tool=tools/morph-compare/real_corpus
python3.13 "$tool/edit_replay.py" target/p22/operations.json target/p22 --inspect
python3.13 "$tool/edit_replay.py" target/p22/operations.json target/follow/edits
python3.13 -m unittest discover -s "$tool" -p test_task_search.py
python3.13 "$tool/replay_code_tasks.py" docs/benchmarks/2026-09-12-code-task-pilot.json --source-cache target/task-search/sources --work-root target/follow/code
```

첫 명령은 기존 실패 사본이 있을 때 불일치로 종료한다. 새 사본은 매번 빈 경로를
지정한다. 파일별 hashes는 원본·기대·실제 순서이며 difference는 첫 차이의 바이트 위치다.
