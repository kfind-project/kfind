# Text의 대형 HTML 블록과 코드 펜스

Text에서 문단 뒤에 HTML 처리 명령, 주석 또는 코드 펜스가 이어질 때, 지역 파서가
확인한 최상위 블록의 물리적 줄 시작에서 검색을 계속합니다. 참조가 남으면 먼저
공유 레이블을 확보합니다. 잘린 창에서 코드 펜스를 열 때 들여쓰기를 유지해 본문의
좌표를 투영합니다. HTML의 닫는 줄은 Text에서 제외하고 코드 펜스 내부의 텍스트는
기존 방식으로 검색합니다.

```mermaid
flowchart LR
  A[디코딩한 원문 창] --> B[독립 문단 경계 확인]
  B -->|창이 가득 차고 문단 경계가 없음| C[지역 파서로 최상위 블록 시작 확인]
  C --> D[참조 레이블과 블록 앞 문단 확정]
  D --> E[물리적 줄에서 HTML 또는 펜스 상태 시작]
  E --> F[닫는 표식 이후 일반 Text 검색]
```

## 연속 자연 원문

1 GiB 연속 Wikimedia 파일은 SHA-256
`a59dbeb8d4e53fa079ed23c6ef48fa1f88a6d72634b8dbd710068edf2cc91878`입니다.
기준 제품 `ad7adad7`의 Text는 오프셋 751,288,703에서 창 경계를 확보하지 못해 종료 2를
반환했습니다. 후보 `4cb51a71f67ed42c55692228cb9806fddc9f8f95`는 앞 문단 뒤의 HTML과
들여쓴 코드 펜스 시작점을 처리하고 파일과 stdin 모두 종료 0을 반환했습니다.

| 모드 | 입력 | 일치 줄 | 고유 core | 전체 상세 JSON SHA-256 |
| --- | --- | ---: | ---: | --- |
| Text | 파일·stdin | 5,861 | 6,446 | `bf3bd1f0a768d89157937d150a47aafdfbb2124f57aa711e7f41c3bd209e4932` |
| Auto | 파일·stdin | 5,991 | 6,603 | `94b076f92b11b96adbe3c002ea359c7afdd69881cd1667dbad48189e52b48147` |

전체 JSON 해시는 입력 경로 필드를 제거한 레코드를 순서대로 계산했습니다. 동일 리소스의
Text count도 5,861줄이었습니다. Text 상세 JSON의 단일 관측은 파일 35.85초·95.86 MiB,
stdin 36.51초·94.92 MiB입니다. Apple M1 Max, macOS 26.6.2, Rust 1.97.0,
Node 26.11.1에서 검증했습니다. [Full POS와 성분 자료 체크섬](2026-12-11-auto-reference-catalog.md)

파일과 stdin, count와 상세 JSON은 모두 `KFIND_DATA_DIR` 방식으로 실행했습니다.
보강 용언은 `data/enriched/predicates.tsv`의 SHA-256
`c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03`을 사용했습니다.
보강 용언이 없는 디렉터리를 `--data-dir`로 지정한 대조 count는 5,796줄이었습니다.
그 환경은 지정 경로만 사용하며, 환경 변수 방식은 작업 디렉터리의 보강 용언도 찾습니다.

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
KFIND_DATA_DIR=DATA_DIR kfind --threads 1 --text --count --no-pager 걷다 INPUT
KFIND_DATA_DIR=DATA_DIR kfind --threads 1 --text --json --no-pager 걷다 INPUT
kfind --data-dir DATA_DIR --threads 1 --text --count --no-pager 걷다 INPUT
```

좁은 디코딩 창을 사용하는 회귀에서 후속 정의로 해석하는 링크, 처리 명령·주석, 들여쓴
코드 펜스의 표시 범위와 코드 안 검색, 종료 상태를 큰 창의 결과 전체와 대조했습니다.
100 MiB Wikimedia의 Auto·Raw 577줄 및 Text 570줄의 상세 JSON도 이전 구현과 일치했습니다.

[줄수와 전체 반환 해시](assets/2026-12-11-text-root-transitions.json)
