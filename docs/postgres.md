# PostgreSQL에서 한국어 문서 검색

다른 서버 연동은 다음 가이드에서 다룹니다. [MySQL](mysql.md) · [MongoDB](mongodb.md)

PostgreSQL의 UTF8 데이터베이스에서 기존 게시글이나 업무 문서 테이블을 검색할 수 있습니다.
15.14, 16.16, 17.6, 18.7에서 text·varchar, RLS, GIN·GiST, 커서, 동시 쓰기,
비동기 HTTP 출력과 Rust 예제를 검증했습니다. 네 버전 모두 후보 조건에
`COLLATE "C"`를 사용합니다. PostgreSQL 18에서 비결정적 정렬 규칙의
`LIKE`는 대소문자가 다른 문자열까지 일치시킬 수 있습니다.
Rust와 JavaScript에서 검색어를 한 번 컴파일하고 SQL로 후보를 읽은 뒤,
같은 매처로 원문 전체를 검증합니다. 애플리케이션이 연결과 트랜잭션을 관리합니다.
읽기에는 대상 스키마의 USAGE와 필요한 열의 SELECT 권한을 사용합니다.

## 개별 일치 처리

일반적인 오타와 분리된 조사는 Rust의 `fuzzy: true` 또는 JavaScript의 `{ fuzzy: true }`로 검색합니다.
`영화 를 봤다`에서 `n:영화`는 `영화`와 `영화 를` 두 범위를 반환합니다.
일치 수는 두 건이고 문서 수는 한 건입니다. 문서 수를 집계할 때는 문서 ID로 중복을 제거합니다.
고유 명사와 같은 표기의 오타까지 검토할 때는 `prepare_fuzzy_recall` 또는 `fuzzyRecall: true`를 선택합니다.

`page`는 한 문서의 일치 전체를 모읍니다. 결과가 많은 문서에서는
Rust의 `Search::visit_matches`나 JavaScript의 `visitMatches`로 일치를 한 건씩 받습니다.
원문 필드와 엔진의 검증 작업 공간은 검색 중에 유지됩니다.

```js
let remaining = 1000;
const progress = await search.visitMatches(rows, 20, (row, field, hit) => {
  saveSync(row.id, field, hit);
  return --remaining > 0;
}, signal);
```

20은 일치한 문서 수의 상한입니다. 이 예시는 페이지 전체의 일치 1,000건에서
멈춥니다. 첫 일치에서 false를 반환하면 존재 여부만 확인할 수 있습니다.
Rust 방문자는 키 참조, 필드 번호와 일치를 받고 `Result<bool, E>`를 반환합니다.
반환값은 `(Page, SearchEnumeration)`입니다.

- `complete`는 후보 소진, `limited`는 문서 수 도달, `stopped`는 방문자 중단입니다.
  중단된 문서도 문서 수에 포함됩니다. 검증 상태는 처리한 부분에 적용됩니다.
  문서 중간에 멈추면 그 키 다음부터 읽을 때 남은 일치가 빠집니다.
- JS는 다음 행을 요청하기 전에 현재 행의 동기 콜백을 마칩니다. 콜백이 Promise를
  반환하면 열거를 멈추고 해당 Promise의 실패 또는 형식 오류를 전달합니다.
  문서별로 기다릴 때는 `page`, 일치별로 기다릴 때는 `postgresSearchAsync`를 사용합니다.
  취소와 출력 오류는 호출자에게 전달되며 커서 정리는 행 반복자가 담당합니다.

## 비동기 일치 스트림

`const matcher = await compileAsync(query, options)`로 만든 Worker 매처를
`await postgresSearchAsync(matcher, ["title", "body"], bound, source)`에 전달합니다.
반환된 조건을 접근 권한과 정렬 조건에 결합합니다. `visitMatchesAsync(rows, limit,
emit, flow)`는 원문을 순서대로 검색하며 각 `emit(row, field, hit)`가 완료될 때까지
기다립니다. `flow`에는 `signal`, `batchSize`, `batchBytes`를 지정할 수 있습니다.
매처는 한 번에 한 요청에 사용하고 완료 후 `free()`로 해제합니다.

`reason`이 `document-limit`이면 마지막 완료 문서 다음부터 조회합니다.
`consumer-stop`은 콜백이 false를 반환한 경우입니다. 중단한 문서는
`documents`에서 제외하며 같은 스냅샷에서 해당 문서부터 다시 처리합니다.
이미 전달된 결과는 중복될 수 있습니다. `exhausted`는 후보를 소진한 상태이며
검증 완료 여부는 `verification`과 `presentationLimited`에서 확인합니다.

[Writable 예제](../tools/postgres/async-stream.mjs)는 16행씩 가져오며 출력이
밀리면 drain을 기다립니다. [HTTP 서버와 연결 풀 테스트](../tools/postgres/test-async.mjs)는
연결 종료를 AbortSignal에 연결합니다. 중단이나 오류가 발생하면 커서를 닫고
롤백한 뒤 연결을 풀에 돌려줍니다. 이미 진행 중인 DB 요청은 드라이버가 반환할
때까지 기다립니다. 트랜잭션이 열린 동안 느린 소비자가 연결을 점유합니다.

## Node.js와 TypeScript

저장소 루트에서 다음 명령으로 SDK를 빌드하고 임시 테이블을 사용하는
[게시글 검색 예제](../tools/postgres/example.mjs)를 실행합니다.
접속 환경 변수는 테스트할 데이터베이스에 맞춥니다. 예제에는 TEMP 권한이 필요합니다.

```sh
scripts/build-npm-package.sh
npm install --prefix target/pg --no-save --no-package-lock pg@8
PGHOST=localhost PGDATABASE=postgres node tools/postgres/example.mjs
PGHOST=localhost PGDATABASE=postgres node tools/postgres/test-async.mjs
```

애플리케이션에서는 `@kfind/kfind`의 `createKfind`와 `postgresSearch`를 가져옵니다.
[커서 예제](../tools/postgres/client.mjs)의 `stream`은 한 연결에서 바인딩한
SELECT를 선언하고 FETCH로 읽습니다. 아래 코드는 읽기 전용 REPEATABLE READ
트랜잭션 안에서 실행합니다.

```ts
const matcher = await engine.compile("권한");
try {
  const search = postgresSearch(matcher, ["title", "body"], 1, { scope: "raw" });
  const rows = stream(db,
    `SELECT id, title, body FROM posts
      WHERE tenant = $1 AND deleted_at IS NULL AND ${search.sql}
      ORDER BY id`,
    [tenant, ...search.parameters], signal);
  const page = await search.page(rows, 20, (row, hits) => {
    console.log(row.id, hits);
  }, signal);
  console.log(page.exhausted, page.verification, page.presentationLimited);
} finally {
  matcher.free();
}
```

`matcher.postgresPredicate(fields, bound, options)`만 호출하면 조건을 따로 받을 수
있습니다. `bound`는 앞에서 사용한 바인딩 수입니다. `sql`은 괄호로 묶인 조건이고
`parameters`는 이어 붙일 문자열 배열입니다. `fallback`은 변환 중 전체 후보로
완화한 이유입니다. 매처가 처음부터 전체 후보를 요구하면 사유가 비어 있습니다.

## Rust

[Rust 예제](../tools/postgres/example.rs)는 동기 `postgres` 드라이버로 임시
게시글 테이블을 만들고 Literal 질의로 한 문서씩 읽습니다. 저장소 밖 소비자
프로젝트의 `src/main.rs`에 예제를 넣고 `kfind`의 경로를 로컬 체크아웃으로 지정합니다.

```toml
[dependencies]
kfind = { path = "/path/to/kfind/crates/kfind" }
postgres = "0.19"
```

```sh
DATABASE_URL='host=localhost dbname=postgres user=postgres' cargo run
```

형태 검색에는 [리소스를 준비한 엔진](retrieval.md)으로 질의를 컴파일합니다.
### Tokio와 tokio-postgres

[비동기 예제](../tools/postgres/async/src/main.rs)는 TEMP 권한이 있는 로컬 DB에서
임시 테이블을 만들고 100,001건의 순서와 검증 상태를 확인합니다.

```sh
export DATABASE_URL='host=localhost dbname=postgres user=postgres'
cargo run --locked --release --manifest-path tools/postgres/async/Cargo.toml -- --slow
```

연결과 읽기 전용 REPEATABLE READ 트랜잭션은 비동기 작업이 소유합니다.
커서에서 16행씩 받은 뒤 동기 방문자를 blocking 작업에 맡깁니다. 한 요청은
한 배치씩 처리합니다. 여러 요청에서 같은 세마포어를 공유하면 최대 두 작업이
검색합니다. 채널에 128건이 쌓이면 소비자가 읽을 때까지 방문자가 기다립니다.
메모리에는 원문 배치와 각 상세 일치의 크기도 포함됩니다.

Ctrl+C와 선택한 `SEARCH_TIMEOUT_MS`는 수신을 종료하고 롤백합니다.
이미 시작한 CPU 작업은 다음 전송이나 검색 종료 시 반환합니다.
`--slow`는 256건마다 3ms를 기다립니다. 예제 전용 의존성은 독립 Cargo
프로젝트에서 관리합니다.

`kfind::postgres::predicate(&plan, &["body"], bound)`는 SQL만 만듭니다.
`postgres::Search::new`는 매처와 원문 옵션을 함께 보관합니다. `page`에
`Result<(키, Vec<Option<원문>>), 오류>`를 내는 이터레이터를 전달합니다.
필드 순서는 선언과 같아야 하며 방문자는 키와 일치한 필드 번호·결과 목록을 받습니다.
드라이버와 검증 오류를 함께 전파하려면 예제처럼 `Box<dyn Error>`를 쓸 수 있습니다.

## 원문과 조건

- 서버와 클라이언트 모두 UTF8을 사용합니다. text와 varchar의 NULL은 건너뛰며
  빈 문자열은 검증할 수 있는 원문입니다. 제목과 본문은 독립된 검색 단위입니다.
  요청에 사용할 열은 애플리케이션에서 허용한 열로 고릅니다. 한 열 이름은
  1~63바이트이며 내부 큰따옴표는 두 번 씁니다. JOIN에서 이름이 겹치면
  서브쿼리에서 고유한 별칭을 부여합니다.
- 원문 열을 그대로 반환합니다. 공백 제거, 대소문자 변환, NFC 변환 없이
  C 컬레이션에서 LIKE를 적용합니다. `!`, `%`, `_`는 이스케이프하며 값은 바인딩합니다.
  대안·교집합을 각 필드에 적용하고 필드끼리는 OR로 합칩니다. NFC와 NFD의
  허용 여부는 질의 정책이 정합니다. 투영된 형태 검색과 필수 앵커가 없는 Fuzzy는
  필터를 통과한 모든 행을 검사합니다.
- NUL과 잘못된 UTF-8을 포함하는 원문은 PostgreSQL text로 저장할 수 없습니다.
  외부 원문과 bytea는 이 어댑터의 지원 범위 밖입니다. 별도 원문이 있는 경우
  해당 행을 빠짐없이 합쳐 같은 revision에서 직접 검증해야 합니다.
  표현 불가능한 앵커, 총 인수 65,535개 초과, 필드 전체에서 전개한 노드 1,024개
  또는 깊이 48 초과 시 조건을 TRUE로 넓힙니다. 기존 바인딩 자체가 한도를 넘으면 오류입니다.
- SQLite의 `SourceIndex`는 별도 gram과 갱신 경로를 관리합니다. PostgreSQL에서는
  기존 SQL과 선택적인 pg_trgm 인덱스를 사용합니다. 원문 열의 컬레이션이
  다르면 아래처럼 조건과 동일한 C 컬레이션을 지정합니다.

```sql
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX posts_body_gin ON posts USING gin (body COLLATE "C" gin_trgm_ops);
-- GiST를 선택할 때의 예시
CREATE INDEX posts_title_gist ON posts USING gist (title COLLATE "C" gist_trgm_ops);
```

인덱스 관리는 스키마 관리자가 수행합니다. 인덱스가 없어도 조건은 같습니다.
한두 글자, 흔한 표현, 추출할 trigram이 적은 패턴은 순차 조회 비용과 비교하세요.
`EXPLAIN (ANALYZE, BUFFERS)`로 실제 필터와 정렬을 포함한 계획을 확인합니다.
SQL 후보 조건만 생략하고 기존 권한·필터를 유지한 채 전체 행을 `page`에 전달할 수도 있습니다.

## 정렬과 일관성

한 행은 한 문서입니다. JOIN이 같은 문서를 여러 번 만들면 EXISTS 또는 고유한
권한 관계를 사용합니다. tenant, 사용자, 문서 상태, 날짜와 카테고리 필터,
soft delete 및 RLS를 적용한 원래 역할과 연결을 유지합니다. 기존 OR 조건은
괄호로 묶고 후보 조건을 AND로 추가합니다. 계산식이나 임의 SQL을 열 이름으로 넘길 수 없습니다.

- 한 검색의 여러 페이지를 같은 읽기 전용 REPEATABLE READ 트랜잭션에서 읽습니다.
  후보 조건을 평가한 행의 원문을 바로 검증합니다. 이 검색 중 커밋된 변경은
  다음 검색에서 반영됩니다. 트랜잭션은 검색이 끝나면 즉시 종료합니다.
- Node 예제는 NULL이 없는 날짜와 고유 ID를 내림차순으로 정렬하고 마지막으로
  반환한 문서의 두 값을 다음 페이지의 `(published,id)<($5,$6)`에 전달합니다.
  Rust 예제는 같은 커서의 남은 행을 이어 읽습니다. 후보에 LIMIT를 걸어 중간에
  소진된 것처럼 전달하면 누락이 생깁니다.
- 문서 제한에 도달하면 `exhausted`는 거짓입니다. 끝을 확인하려면 다음 페이지를
  읽습니다. 한 문서의 일치는 전부 반환합니다. 개별 일치 페이지가 필요하면
  호출자가 문서 안의 필드와 일치 위치도 보관합니다. 상세 결과의 원문 범위는
  Rust에서 UTF-8 바이트, JavaScript에서 UTF-16 코드 단위입니다.
- 실제로 검사한 필드의 검증 상태는 JavaScript에서 집합, Rust에서 가장 높은
  상태로 집계합니다. 미일치 필드의 불완전 상태도 포함합니다. 모든 행의 진단이
  필요하면 전체 조회를 사용합니다. 취소는 행 사이에서 관찰합니다. 진행 중인
  SQL은 드라이버에서 취소합니다. 방문자 오류, 연결 종료, 취소 시 부분 출력을
  폐기하고 롤백합니다. 새 연결에서는 첫 페이지부터 다시 검색합니다.
