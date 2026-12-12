# SQLite Raw 정밀 검색의 원문 후보

Raw에서 Precise만 사용하는 검색은 표준 형태 앵커에서 후보를 만들고 문맥 검사로
후보를 선별합니다. 공개 매처는 그 앵커 조건을 SQLite에 전달할 수 있습니다.
기준 7e6a426dc64c179f40173a4288cd722692e2591c의 공개 후보 계획은 이 경로에서
전체 문서 조건을 반환합니다. 후보 러너 5ba8c512b87a69e2784453eac7c282f4b9b078f4는
같은 SQLite DB의 직접 스캔, 별도 expert 매처의 후보 계획, 공개 Precise 매처의
후보 계획을 비교합니다.

Apple M1 Max(32 GiB), macOS 26.6.2 arm64, Rust·Cargo 1.97.0, bundled SQLite 3.54.1
release에서 [고정 Kubernetes 원문 DB와 입력 SHA-256](2026-12-12-sqlite-public-candidate-plan.md)을
공유했습니다. 내장 프로필의 통사 정밀도를 사용했습니다. 새 프로세스 예열 1회와 측정
5회를 수행하고 질의별 실행 경로를 프로세스마다 3회 교대로 실행했습니다.

```sh
cargo build --locked -p kfind-sqlite \
  --features bundled,kfind/robust,kfind/contextual-evidence --example scale --release
scripts/benchmark-run.sh run --name sqlite-precise-candidate-validation -- bash -e -c '
  for run in 0 1 2 3 4 5; do
    /usr/bin/time -l target/release/examples/scale public-precise "$1" 3 \
      > "precise-$run.jsonl" 2> "precise-$run.time"
  done
' bash "$db"
```

전체 지연은 같은 공개 Precise 매처의 최초 컴파일, 후보 SQL 준비, 원문 조회와 상세
검증을 더한 값입니다. 아래 시간은 프로세스별 중앙값 다섯 개의 중앙값입니다.

| 문서 | 질의 | 인덱스 후보 | 일치 문서 / 범위 | 직접 스캔 ms | expert 후보 계획 ms | 공개 후보 계획 ms |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1,000 | `v:검증하다` | 89 | 58 / 125 | 26.832 | 7.854 | 7.706 |
| 1,000 | `(n:권한 \| n:사용자) v:확인하다` | 357 | 23 / 27 | 43.646 | 33.621 | 33.436 |
| 10,000 | `v:검증하다` | 138 | 76 / 86 | 19.508 | 1.957 | 1.752 |
| 10,000 | `(n:권한 \| n:사용자) v:확인하다` | 259 | 20 / 20 | 31.570 | 4.601 | 4.267 |

세 경로의 문서 ID, 원문·atom 범위, 질의 경로, 출처, 통사 상세 근거와 결과 문서의
검증 상태가 일치했습니다. 10,000행 구 질의의 전체 지연 범위는 직접 스캔
31.434–32.157 ms, 공개 후보 조회 4.251–4.328 ms였습니다. 첫 실행 중앙값은
31.480 ms와 4.267 ms였습니다. 세 경로를 합친 프로세스 peak RSS는 1,000행
13.828 MiB(13.688–13.891), 10,000행 13.734 MiB(13.547–13.781)였습니다.
이 비교에서 인덱스 데이터와 조회 SQL 형식은 공유했습니다.

러너 SHA-256 `38602892cfba3db2194c6d59289d3459f9074daed42907421b2a7a57b285d43e`.

## 구축 순회 실험

동일 원문을 사용해 기존 1–3 gram 생성 순회(90f3e9eddd128d8988fc5d6e4c8312522baec91c)와
최근 세 문자 시작점을 유지하는 한 번의 순회를 비교했습니다. 빌드 명령은
`cargo build --locked -p kfind-sqlite --features bundled --example scale --release`,
실행은 `/usr/bin/time -l scale build NEW_DB_PATH < CORPUS.jsonl`입니다. 기준과 후보를
번갈아 새 프로세스에서 실행했고 예열 1회 뒤 5회의 중앙값을 기록했습니다.

| 문서 | 구축 기준 → 후보 ms | 재구축 기준 → 후보 ms | 추가 인덱스 바이트 |
| ---: | ---: | ---: | ---: |
| 1,000 | 1,557.54 → 1,579.55 | 1,705.09 → 1,613.12 | 6,430,720 |
| 10,000 | 1,802.26 → 1,806.78 | 1,842.42 → 1,790.60 | 8,724,480 |

두 구현이 생성한 DB의 바이트가 일치했습니다. 구축 중앙값은 두 규모에서 증가했고
재구축의 측정 범위는 겹쳤습니다. 전체 구축의 이점이 확인되지 않아 기존 순회를
유지합니다.
