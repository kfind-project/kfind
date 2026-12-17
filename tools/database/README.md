# 데이터베이스 연동 시험

## 서버 실행 취소

아래 MySQL과 MongoDB 드라이버 및 `npm install --prefix target/pg --ignore-scripts --no-save pg@8.23.1`을 준비합니다.
`scripts/benchmark-run.sh run --name db-cancel -- bash tools/database/cancel.sh`는
Docker에 PostgreSQL 17, MySQL 8.4, MongoDB 8.0 전용 인스턴스를 만들고 종료합니다.
별도 연결에서 현재 시험 요청을 식별한 뒤에만 취소합니다. 서버 취소 권한이 필요한
시험입니다. 임의의 운영 연결에서 실행하지 마세요.

### 동일 스냅샷에서 중단 후 재개

Rust 드라이버 검사는 npm 패키지의 Full 자료를 준비한 뒤
`bash tools/database/cancel.sh --rust`로 실행합니다. 각 예제의 잠금 파일을 사용해
전용 서버에서 한글 두 필드와 배열 경로의 UTF-8 범위를 대조합니다.
소비자가 중단한 행은 버리고 마지막 완료 키 다음부터 같은 스냅샷에서 읽습니다.
PostgreSQL에서 대기 쿼리를 취소할 때는 저장점으로 돌아가 트랜잭션을 유지합니다.
MySQL은 해당 쿼리만 종료하고 MongoDB는 별도 요청을 종료한 뒤 기존 세션을 확인합니다.

아래 드라이버와 npm 빌드를 준비하고 저장소 루트에서 실행합니다.

```sh
python3 tools/release/parity/build.py resume
KFIND_RESUME_NATIVE="$PWD/target/resume" bash tools/database/cancel.sh --resume
```

전용 컨테이너에서 PostgreSQL과 MySQL은 반복 읽기, MongoDB는 단일 노드
replica set의 snapshot 세션을 사용합니다. 별도 연결로 본문을 바꾼 뒤 같은
읽기 결과를 확인합니다. JS 드라이버로 가져온 행을 Rust 검사기에도 전달해
후보 조건, 인자 순서, 완료 키와 재조회 범위를 비교합니다.
환경 변수를 생략하면 JS 동기와 Worker 검사만 실행합니다.
중단 행의 출력은 폐기하고 마지막 완료 키 다음부터 다시 조회합니다.
후보 한도에 도달한 검사는 새 정책에서 나머지 전체를 허용합니다.

| Node 드라이버 | 요청 소유자와 취소 | 시간 제한 | 후속 작업 |
|---|---|---|---|
| pg | 전용 연결의 PID에 pg_cancel_backend | statement_timeout | 실패한 트랜잭션 rollback 후 재사용 |
| mysql2 | 대여한 연결의 threadId에 KILL QUERY | MAX_EXECUTION_TIME | rollback 후 재사용 |
| mongodb | 고유 comment로 찾은 작업에 killOp | maxTimeMS | 커서 close 후 같은 풀에서 ping |

매처 소비를 멈춘 뒤에도 드라이버가 실행 중인 경우 호출자가 서버 작업을 취소합니다.
취소 응답과 실행 종료를 확인한 뒤 연결을 반환합니다.

격리한 시험용 MySQL 데이터베이스와 MongoDB replica set의 데이터베이스 이름을
포함한 연결 URI를 MYSQL_URL과 MONGO_URL로 설정합니다. MySQL 연결은 utf8mb4,
MongoDB 단일 노드는 directConnection=true를 사용합니다. 저장소 루트에서 실행합니다.
MySQL의 caching_sha2_password 전체 인증에는 TLS 또는 신뢰하는 서버 공개 키가
필요합니다. 드라이버에서 연결을 구성할 때 해당 서버의 인증 설정을 사용합니다.

```sh
scripts/build-npm-package.sh
npm install --prefix target/db --ignore-scripts --no-save mysql2@3.26.6 mongodb@7.10.0
node tools/database/test.mjs
```

시험은 임시 MySQL 테이블과 실행별 MongoDB 컬렉션에서 실행됩니다.
standalone에서는 `STANDALONE=1`을 설정해 고정 원문으로 검사합니다.
[MySQL](../../docs/mysql.md)과 [MongoDB](../../docs/mongodb.md)의 필드 순서,
접근 조건, 두 SQL 모드와 두 collation에서 동기·비동기 결과를 비교합니다.

## 응답과 오류

`node tools/database/test-stream.mjs`는 [HTTP 처리기](stream.mjs)에 시험용
게시글을 전달하고 동률이 있는 정렬 키, 한 페이지의 마지막 문서, 느린 출력과
중간 취소를 검사합니다. mysqlStream에는 풀을, mongoStream에는 같은 연결의
`{client, posts}`를 전달합니다. tenant는 인증된 요청에서 얻습니다. 공통
respond는 EJSON으로 ID 타입을 보존하고 마지막 줄에 처리 상태를 기록합니다.
필드별 열거와 검증 상태는 각각 enumerations와 verification 배열로 전달합니다.
클라이언트가 연결을 끊으면 진행 중인 Worker를 취소합니다. MySQL은 이미
요청한 묶음을 수신한 뒤 rollback합니다. 종료 대기가 필요하면 매처를 반환한 뒤
요청 전용 풀의 `free()` 완료까지 기다립니다.

`node tools/database/test-errors.mjs`는 만료 시험 전용 replica set을 사용합니다.
시험 인스턴스를 시작할 때 `--setParameter transactionLifetimeLimitSeconds=2`와
`--setParameter minSnapshotHistoryWindowInSeconds=1`을 지정합니다. 해당 URI를
이 명령에만 전달합니다. 검사에는 getParameter 권한이 필요합니다.

## 원문과 인덱스

[한국어 위키백과](https://dumps.wikimedia.org/kowiki/20261201/)의 pages-articles
XML 압축 파일 경로를 KOWIKI로 지정합니다. 두 DB에 wiki_lines와 wiki_pages를
새로 만들고 원문을 보관합니다. 인덱스 실험은 별도 복제본에서 수행하며
MongoDB serverStatus 권한이 필요합니다.

```sh
set -o pipefail
for table in wiki_lines wiki_pages; do
  python3 tools/database/extract.py "$table" "$KOWIKI" | node tools/database/load.mjs "$table"
done
node tools/database/indexes.mjs
node tools/database/bench.mjs 1000 100000 1000000 121889
QUERY=이 MODES=scan,candidate,single,batch node tools/database/bench.mjs 1000
for n in 1 2 4; do node tools/database/concurrency.mjs "$n"; done
```

121889는 전체 문서 표본입니다. 나머지는 줄 표본에서 처음 N개를 사용합니다.
OPTIONS는 검색 옵션 JSON입니다. 출력에서 backend 0은 MySQL, 1은 MongoDB입니다.
각 표본의 순서 있는 상세 해시와 검증 상태를 비교하고 불완전하면 오류를 반환합니다.

## Rust 비동기 실행

위의 wiki_lines를 준비한 뒤 저장소 루트에서 실행합니다. 별도 예제의 Tokio
작업이 64행씩 읽고 blocking 작업 하나에서 매처를 공유합니다. 일치 채널은
64건까지 보유합니다. Ctrl-C로 수신을 끝내면 송신자가 중단하고 연결을 정리합니다.
관계 시험은 양쪽 DB에 작은 표본을 만들어 주어 관계의 경로와 근거를 대조합니다.

```sh
cargo run --manifest-path tools/database/async/Cargo.toml --release --locked
cargo test --manifest-path tools/database/async/Cargo.toml --release --locked
```
