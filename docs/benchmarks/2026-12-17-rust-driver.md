# Rust 드라이버의 중단과 재개

1b2ebde08에서 두 예제 모두 cargo metadata --locked와 cargo check --locked
--all-targets가 잠금 갱신 필요로 중단됐다. tools/postgres/async의 로컬 패키지는
2.1.0, tools/database/async는 2.2.0이었다. Cargo 1.97.0으로 5개씩 2.3.0에
맞췄고 외부 패키지 변화는 없다. 추적 manifest 20개, 잠금 8개 중 로컬 kfind와
연결된 작업 공간은 7개다. 독립 Lindera 실행기는 자체 버전을 쓴다.

macOS arm64에서 f3be5745f의 `python3 tools/release/rehearse.py 2.4.0`은
13개 파일을 변경했고 반복 변경 0개, 이전 PostgreSQL 잠금 복원 시 경로와
set-version 명령을 출력하고 실패했다. 복구 뒤 일곱 작업 공간 모두 locked 빌드를 통과했다.

`bash tools/database/cancel.sh --rust`로 전용 컨테이너에서 아래 조합을 확인했다.
각 서버는 9개 중단 위치 × 방문 중단과 소비자 오류, 후보 문서·바이트 직전/동일/직후
6개, 시간 만료 1개로 25회 재조회했다. 이전 JS 검사와 별개다. 한글 두 글자를 검색해
255·256·257개, 총 768개의 문서 키·필드·배열 위치·바이트 범위를 순서대로 대조했다.
별도 연결로 내용을 바꿔도 최초 스냅샷이 유지됐다. 재개 누락·중복·순서 차이와 중단 후
추가 전달은 각각 0개였다.

| 서버 | 드라이버 | 대기 쿼리 취소 | 정리 확인 |
|---|---|---|---|
| PostgreSQL 17 | tokio-postgres | 57014, 저장점 복구 | FETCH 2 뒤 커서 목록, 세션 종료, 연결 작업 join |
| MySQL 8.4 | mysql_async | 1317, 트랜잭션 유지 | LIMIT 2, rollback, 세션 목록, 풀 종료 |
| MongoDB 8.0 | mongodb | 11601, 별도 작업 종료 | batchSize 2 소진, currentOp, snapshot 세션 반환과 클라이언트 종료 |

서버 취소 후 같은 스냅샷에서 원래 4번 행을 다시 읽었다. 각 검사는 새 데이터베이스에서
실행하며 종료 시 전용 컨테이너를 제거한다. 프로세스와 서버를 재시작한 뒤의 스냅샷
복구는 이 검사의 범위에 들어가지 않는다.
