# 추가 UD 표본의 사전 고정

검색 결과를 읽기 전에 다음 기준으로 3,000쌍을 고정했다.
UD GSD train과 KSL dev는 과거 일부 평가에 쓰인 출처다. 이번에 선별한 쌍은
추가 자동 대조군으로 분리한다. 작성자 전체와 다른 연구의 중복까지 보증할 수 없어
독립 판독 실적은 별도로 센다.

```sh
PYTHONPATH=tools/morph-compare/python python3 tools/release/parity/holdout.py CORPUS target/input.jsonl target/sealed
target/upgrade DATA < target/sealed/input.jsonl
```

[생성기](../../tools/release/parity/holdout.py)가 원문 SHA-256을 확인한다.
[회귀 표본](2026-12-17-upgrade-review.md)의 KSL ID 둘째 구성요소가 같은 자료를 빼고,
NFC 문자·숫자 5글자 집합의 80% 이상이 앞 문서 하나에 포함된 문장도 뺀다.
시드 20261218, 출처·문장 ID·질의 SHA-256 순서로 층별 한 문장 한 질의를 뽑는다.
GSD와 KSL에서 각각 표면이 겹치는 음성 후보 600/60, 접두사가 없는 양성 700/80,
명사 600/80, 용언 800/80이다. 쉬운 음성 조합은 추가하지 않는다.

정답은 해당 원형 및 지정 품사의 UD 분석이 있는 모든 어절의 UTF-8 범위다.
무접두사는 품사를 합친다. 한 어절은 연속 구간으로 보며 대안은 같은 구간에서 한 번 센다.
음성은 빈 집합이다. 문서와 범위의 TP·FP·FN을 각각 비교하고 표본을 본 뒤 정답은 변경하지 않는다.
분석 후보의 순위는 채점하지 않는다. 문서별로 재표집한다.

| 파일 | SHA-256 |
|---|---|
| 검수 입력 input.jsonl | 395b4cb7b76261862301cb59bece79ac8d10b1fdada2d552dd7c0d430af13605 |
| 정답 key.jsonl | 1fd1f4a04c81698b29cf52a4e0c8197ed37f30e352d8f9d77e70a5e0f2fafa6c |
