# Node 사전 검증과 첫 검색

5ac8a8dca와 6e8ea833c에서 [같은 설치 절차](2026-12-15-module-worker.md)로 만든
두 tarball을 target/follow/base와 target/follow/profile에 설치한다.
M1 Max, Node 26.15.0에서 OS 캐시를 유지하고 구성마다 새 프로세스를 썼다.

```sh
scripts/benchmark-run.sh run --name profile-pair -- node scripts/fixtures/npm-worker/profile.mjs target/follow/base target/follow/profile
```

[‘걷다’ 두 건](2026-12-15-integrated.md)의 첫 검색 ms 중앙값(범위)이다.
기준과 후보 각각 기본·Minimal·Standard·Full·수동 계측 순서로 1회 예열하고
전체 순서를 매회 뒤집어 10회 측정했다. 마지막 열은 최대 RSS 중앙값 MiB다.

| 구성 | 기준 | 후보 | 기준/후보 RSS |
|---|---|---|---|
| 기본 | 219.19 (218.47–224.74) | 219.92 (219.19–224.91) | 201.09/200.91 |
| Minimal | 21.84 (21.34–22.32) | 21.98 (21.40–22.40) | 107.36/107.64 |
| Standard | 357.28 (355.98–365.46) | 236.76 (236.47–240.99) | 201.27/201.09 |
| Full | 357.16 (355.98–366.96) | 236.88 (236.13–240.05) | 201.23/201.31 |

Standard는 33.7% 단축됐다. import 7.24/7.24, 생성 20.38/20.20, 재검색
0.70/0.69ms다. Minimal은 추가 파일이 없고 나머지는 세 파일을 각각 한 번 설치한다.
명시 프로필은 고정 SHA-256을 대조한다. 기본 설정 대비 Standard의 차이는
138.09에서 16.84ms가 됐다.

수동 계측은 기본 검색 뒤 새 엔진에서 같은 세 파일을 순차 설치했다.
후보의 파일 읽기/Node 해시/복사 포함 설치 중앙값 ms는 full-pos.bin(4374674 B)
0.93/2.19/28.90, predicates.enriched.tsv(43550 B) 0.20/0.04/1.41,
morphology-component-compact.kfc(37321433 B) 7.18/15.64/136.39다.
각 해시는 스크립트의 detail에 기록된다. 컴파일 0.30, 검색 0.64 중 첫 일치까지
0.51ms다. 동시 로딩과 순차 계측의 시간은 합산하지 않는다. 브라우저 다운로드,
Worker 재사용, WASM 복사의 단독 비용은 미측정이다.
