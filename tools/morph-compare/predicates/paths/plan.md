# Smart 동사 경계의 원문 평가

기준은 cb5f3fdda88b4af12ac67990f245bac23fdd9ea6이다. #1740의 제품과 동일하다.
기존 [경계 감사](../../../../docs/benchmarks/2026-12-17-grammar-boundaries.md)의
보존된 target/boundary, target/precision, target/grammar를 읽는다.
실행 위치는 저장소 루트다. 생성 파일과 비공개 원문은 target/path-review에 둔다.

```sh
d=tools/morph-compare/predicates
export PYTHONPATH=$d/grammar:$d/precision:$d/boundary
shasum -a 256 -c $d/boundary/sha256.txt
shasum -a 256 -c $d/boundary/reserve-sha256.txt
python3 $d/paths/restore.py
python3 $d/paths/losses.py
python3 $d/paths/freeze_inputs.py
python3 $d/paths/seal_inputs.py
```

restore.py는 이전 부록 없이 cases.tsv와 2차 판정, 실제 반환, 예비군 양쪽 표본을
대조한다. keys.tsv의 문서·구간·질의·시작·끝·모드가 고유 키다.
1,030행의 SHA-256은 e37da63e232be2d5bc70225fe458ea215abedb765354cdfdc8839860502ec52f다.
losses.py는 81,346개 단순 삭제를 출처·경계·기존 경로별로 나눠
loss-cb5f/ 시드로 순위를 정한다. 2,615개 표본의 포함 확률은 n/N, 가중치는 N/n이다.
sample 열은 추출 여부다. 직접 판정은 별도 원장에서 관리한다.

## 평가 동결

위키책·위키인용집·위키낱말사전 덤프의 SHA-256은 순서대로 다음과 같다.

```text
8338058bece0b339f24dc5b9d4cced0e7e368ef6f63b126f4a97187fc64d0920
8788ac35a2fd0e14c11e6507e05d2f6df5a016a3be17f12bef4e447da11da947
58eb9863fdae82ba601deac359a2c567167271dfd0fb9730457c7302d344f11f
```

기존 문서 ID와 한글 중복 키를 제외하고 paths-cb5f/와 문서 ID의 해시로 분할한다.
위키책의 서술 종결 문장 26개, 위키인용집의 구어체 후보 11개, 사전 38,286개를
각각 평가한다. 인용은 실제 대화의 대리 표본이며 중복 키로 걸러지지 않는 변형은
남을 수 있다. 마지막 단계는 비공개 manual.tsv의 doc, part, surface, yes, no 열을
사용한다. 직접 선주석한 양성과 음성은 각각 6·3·3개다.

| 파일 | SHA-256 |
|---|---|
| inputs.tsv | 92651e240211cab2b0205881ea6ae4cbb857993ebe92413175ea7f9801bc24ff |
| gold.tsv | a88753b601c0ad6d5a6afdba4bdf8ca4e69f65a8d125f78af0f9c31bd4820c26 |
| queries.tsv 1,021개 | 2e308cde56068afd607df6b77c87d3af55ec2aecf7b1eed09d8f026f86c4b087 |

구현 동결 후 각 출처에 grammar/sample.py의 grammar-1302644/ 순위를 적용한다.
빌드별 최대 2,000개 합집합을 가림 검토한다. V와 H의 합을 전체로 나눈
보수적 정밀도 목표는 출처별 90%다. 완료분은 M과 U를 분모에서 뺀다.
원형별 평균과 관측 수, Wilson 95% 구간, 문서 단위 쌍별 2,000회 재표집
차이 구간을 구분한다. 선주석에서 틀린 범위는 FP와 FN으로 함께 센다.
결과를 열고 수정한 경우 해당 분할은 회귀군으로 옮긴다.
