# SQLite 형태 검색

다른 서버 연동은 다음 가이드에서 다룹니다. [MySQL](mysql.md) · [MongoDB](mongodb.md)

`kfind-sqlite`는 호출자가 소유한 `rusqlite::Connection`에서 SQL 스칼라 함수와
문서 단위 문자열 인덱스를 제공합니다. 저장소의 Rust 예제 또는 Git 소스 의존성으로
사용할 수 있습니다. 인덱스는 SQLite 3.45.3 이상과 FTS5가 필요합니다.
시스템 SQLite에 FTS5가 없으면 `kfind-sqlite`의 `bundled` 기능으로 빌드할 수 있습니다.

## 기존 원문 테이블 검색

```rust
use kfind::{CompileOptions, ResourceBundle};
use kfind_sqlite::register_functions;

register_functions(
    &connection,
    ResourceBundle {
        full_pos: Some(&full_pos_bytes),
        enriched_predicates: Some(&enriched_predicate_tsv),
        component: Some(component_bytes),
    },
    CompileOptions::default(),
)?;
```

```sql
SELECT id FROM documents WHERE kfind_match(body, :query);
SELECT id, kfind_matches(body, :query) FROM documents;
```

바인딩한 질의는 가능한 동안 SQLite auxdata의 컴파일 결과를 재사용합니다. TEXT
인자 중 하나가 NULL이면 NULL을 반환합니다. 빈 원문은 일치가 없으며, 잘못된 질의와
UTF-8·타입 오류는 SQL 오류입니다. `kfind_match`는 boolean을 반환하고 관측한 구조
검증 불완전 상태를 오류로 보고합니다. `kfind_matches`는 JSON 원문 byte offset,
route, provenance와 `structuralVerificationIncomplete`를 반환합니다.
일치가 많으면 반환할 JSON 문자열도 커집니다. 문서별 결과 수를 제한할 때는
`SearchOptions::max_matches_per_document` 또는 `verify_rows`의 상한을 사용합니다.

## 후보 예산과 재개

`CandidateBudget::new(kfind::database::Policy { max_candidate_documents: Some(100),
..Default::default() })`를 만들고 `store.search_with_budget(&matcher, options,
&mut budget, visit)`에 전달합니다. `original`은 원래 후보 범위이고 `selection`은
SQLite 계획입니다. `Partial`은 일부 조건을 완화한 제한 조회입니다.
`allow_full_scan: false`이면 직접 스캔과 전체 후보로 완화된 계획 모두
원문 조회 전에 `BudgetStop::FullScan`으로 멈춥니다.

탈락 문서도 검증을 마치면 문서 수와 UTF-8 바이트에 포함합니다. 한도와 같은 크기는
허용합니다. `stop`과 `last_verified`를 확인하고 같은 읽기 트랜잭션에서
`budget.extend(100, 0, Duration::ZERO)`로 문서 예산을 100개 추가한 뒤 같은
호출을 반복합니다. 시간은 예산 생성부터 대기 시간을 포함하며 문서 경계에서 검사합니다.
SQLite 실행 자체의 취소는 연결 소유자가 담당합니다. 스냅샷이 끝났다면 해당 예산과
커서를 폐기하고 새 검색을 시작합니다.

`verify_rows_with_budget`은 호출자가 연 행을 검증합니다. SQL 계획 검사와 실행은
호출자가 맡고, 한도 초과 행을 포함하도록 마지막 검증 ID 다음부터 다시 조회합니다.
NULL 원문은 건너뜁니다. 행별 스칼라 함수에는 누적 예산이 없습니다.

## 참조 인덱스 생성 및 검색

```rust
use std::ops::ControlFlow;

use kfind::CompileOptions;
use kfind_sqlite::{IndexedStore, SearchMode};
use rusqlite::Connection;

let mut db = Connection::open("search.db")?;
IndexedStore::create(&mut db)?;
let tx = db.transaction()?;
let store = IndexedStore::open(&tx)?;
store.upsert(1, "길을 걸었다.")?;
store.upsert(2, "길을 고쳤다.")?;
tx.commit()?;

let store = IndexedStore::open(&db)?;
// Initialize engine once with the same resource profile as above.
let matcher = engine.compile("걷다", &CompileOptions::default())?;
let status = store.search(&matcher, SearchMode::Indexed, |document| {
    println!("{} {:?}", document.id, document.matches);
    ControlFlow::Continue(())
})?;
```

`create`는 main schema에 관리 테이블을 설치하는 최초 작업입니다. 기존 DB의 원문은
호출자가 읽어 `upsert`로 backfill합니다. 묶음은 하나의 transaction에 넣을 수
있습니다. 이후 재개방에는 `open`을 사용합니다. `upsert`와 `delete`는 원문 및
posting을 함께 수정하며, rollback은 둘 다 되돌립니다. 쓰기 연결은 각각
`IndexedStore::open`으로 gram 함수를 등록하고 관리 테이블은 스토어 API로 수정합니다.
`check_integrity`는 posting과 원문의 일관성을 검사하고 `rebuild`는 현재 원문에서
인덱스를 다시 생성합니다. 포맷 불일치와 필수 schema 누락은 `open`에서 오류로 보고합니다.

원문을 1–3 Unicode scalar 길이의 부분 문자열로 나누고 중복을 제거해 ASCII 검색어로
저장합니다. 따라서 사전이나 형태 규칙이 달라져도 같은 인덱스를 사용할 수 있습니다.
`Indexed`는 SQLite에서 앵커의 gram 조건을 검사합니다. 계획이 전체 후보를 요구하면
원문을 스캔합니다. `Scan`은 모든 원문을 직접 검증합니다.

결과는 문서 ID 오름차순으로 전달합니다. 방문 함수에서 `Break`를 반환하면
`SearchStatus.exhausted`는 `false`입니다. 이어서 검색할 때 마지막으로 받은 ID를
`SearchOptions.after_id`에 전달합니다. 페이지가 같은 원문을 보도록 하려면 읽기
transaction 안에서 실행합니다. 문서당 일치 수 상한이나 SQLite 중단에 도달하면
오류가 반환되며 이미 전달된 결과는 부분 결과입니다.
같은 스냅숏에서 검색하려면 방문 함수에서도 검색 연결을 읽기 전용으로 사용합니다.

희소한 앵커가 있는 검색은 인덱스로 원문 검증량을 줄일 수 있습니다. 권한 필터로
범위가 이미 작거나 흔한 형태가 대부분의 행에 있으면 범위 SQL의 직접 스캔도
비교합니다. 인덱스 실행에서는 단순한 gram 집합을 FTS Boolean 조건으로 보낸 뒤
원문을 검증하고, 깊게 중첩된 경우 SQL 집합 연산으로 공통 경로를 공유합니다.

## 기존 테이블의 인덱스

`SourceIndex`는 기존 main schema의 원문을 그대로 읽습니다. 인덱스마다
고유한 이름, rowid 별칭인 `INTEGER PRIMARY KEY`와 검색할 TEXT 열을 지정합니다.
`create`는 원문을 읽어 backfill하고 같은 쓰기 transaction에서 인덱스와
유지 trigger를 설치합니다. 여러 field는 이름을 달리해 각각 설치합니다.

```rust
use kfind_sqlite::{SourceIndex, SourceIndexSpec};

db.pragma_update(None, "recursive_triggers", true)?;
let index = SourceIndex::create(&mut db, SourceIndexSpec {
    name: "document_body",
    table: "documents",
    id: "id",
    text: "body",
})?;
```

설치·제거에는 원문 읽기와 같은 SQLite DB에서 테이블·view·trigger를 생성하거나
제거할 권한이 필요합니다. 일반 쓰기 연결마다 `recursive_triggers`를 활성화한
뒤 `register_source_index_writer(&db)`를 호출합니다. 이 설정은 SQLite
`REPLACE`가 교체한 행의 삭제 trigger도 실행하도록 합니다. Writer 초기화 또는
trigger 실행에 실패하면 원문 변경도 실패합니다. 설치한 객체와 원문 schema를
변경할 때는 인덱스를 제거하고 변경된 schema에서 다시 설치합니다.
`rebuild`와 `check_integrity`는 원문과 posting을 대조하는 운영 작업이며
`drop_index`는 원문 테이블을 보존합니다. 원문 DB 쓰기 권한 없이 연결하는 경우
이미 설치된 인덱스를 읽거나, 조회 권한 범위에서 일관된 별도 인덱스를 사용합니다.
DB 설정에서 trigger를 비활성화한 채 원문을 쓰면 인덱스가 오래될 수 있습니다.
이 경우 인덱스를 다시 사용하기 전에 `check_integrity`와 `rebuild`로 동기화를 복구합니다.

### 기존 SQL 검색 범위

일반 사용자 질의 `권한 확인하다`로 기존 테이블의 backfill, 추가 쓰기와 tenant
범위 검색을 실행하는 [Rust 예제](../crates/kfind-sqlite/examples/smart_source.rs)가
있습니다. 초기화 때 받은 full POS·enriched predicate·component를 검색마다 다시
읽을 필요가 없습니다.

```sh
cargo run --locked -p kfind-sqlite --features bundled --example smart_source -- \
  /path/to/lexicon.bin data/enriched/predicates.tsv /path/to/morphology-component-compact.kfc
```

`index.candidate_ids(&matcher.candidate_plan())?`의 `Some`은 한 열 `id`를
반환하는 subquery입니다. `None`이면 scope를 그대로 검색합니다.
후보 바인딩을 먼저 넣고, 서비스의 범위 값을 뒤에 바인딩합니다. 조회 SQL은
서비스가 작성하고 ID와 원문을 순서대로 반환합니다.

```rust
use std::ops::ControlFlow;
use kfind_sqlite::verify_rows;
use rusqlite::{params_from_iter, types::Value};

let candidate = index.candidate_ids(&matcher.candidate_plan())?;
let restriction = candidate.as_ref().map_or_else(String::new, |ids| {
    format!(" AND d.id IN ({})", ids.sql())
});
let mut values = candidate.as_ref().map_or_else(Vec::new, |ids| ids.parameters().to_vec());
values.push(Value::Integer(principal_id));
let mut statement = db.prepare(&format!(
    "SELECT d.id, d.body FROM documents d
     WHERE EXISTS (SELECT 1 FROM grants g WHERE g.document_id=d.id AND g.principal_id=?{})
     {restriction} ORDER BY d.id",
    values.len(),
))?;
let mut rows = statement.query(params_from_iter(values))?;
let status = verify_rows(&mut rows, &matcher, None, |document| {
    results.push(document);
    ControlFlow::Continue(())
})?;
```

라이브러리는 설치 시 받은 식별자를 검증하고 인용합니다. 호출자는 기존 SQL에
사용하는 식별자와 조건의 출처를 관리하고 값은 바인딩합니다. 권한 scope를
적용한 결과 행만 형태 검증으로 전달합니다. `verify_rows`는 NULL 원문을
건너뛰며 빈 문자열은 matcher의 입력으로 처리합니다. JOIN에서 중복 행이 생기면
원문 조회 단계에서 같은 ID와 field를 중복 제거합니다. 검증 후 결과를 제한하거나
정렬하며, 여러 페이지가 같은 데이터에 속해야 하면 읽기 transaction에서 유지합니다.

공개 `Engine::compile`에서 준비한 `SearchMatcher`도 이 SQL에 연결할 수 있습니다.
`index.candidate_ids(&matcher.candidate_plan(source_options))?`로 후보를 얻고
조회한 각 원문을 `matcher.search(body, source_options)`로 검증합니다. 반환된
`SearchProgress`를 문서별로 확인할 수 있습니다. Raw와 Literal은 앵커를 사용하며
Raw의 Precise에도 같은 앵커가 적용됩니다. Raw Fuzzy는 복합 질의의 Literal atom으로
후보를 좁힐 수 있습니다. 형태 검색의 표현 투영과 필수 앵커가 없는 Fuzzy는 후보 제한이
`None`이므로 서비스의 전체 조회 범위를 검증합니다.

## 설치와 실행 경계

| 방식 | 설치와 필요한 권한 |
| --- | --- |
| Rust와 `rusqlite` | `publish=false`인 `kfind-sqlite`를 workspace 또는 Git revision으로 고정합니다. 기존 연결에서 SQL 함수와 인덱스를 사용할 수 있습니다. |
| Node.js와 WASM | 제공되는 SQLite 드라이버의 SQL을 실행하고 `@kfind/kfind`로 후보 원문을 검증합니다. 드라이버와 인덱스 계획은 호출자가 소유합니다. |
| 호출자 관리 SQL과 인덱스 | 원문에 대한 조회 권한이 필요합니다. 인덱스는 대상 snapshot과 일치해야 합니다. |
| 관리형 `IndexedStore` | 별도의 원문 테이블을 소유할 때 사용합니다. 원문과 인덱스는 한 SQLite DB에서 갱신됩니다. |

SQLite loadable extension에는 플랫폼별 공유 라이브러리와 호스트의 extension
loading 허용이 필요합니다. kfind의 SQLite 함수는 Rust 연결에 등록하고,
Node.js는 WASM 패키지와 드라이버의 공개 API를 사용합니다.
[`node:sqlite` 예제](../tools/retrieval-prototype/sqlite-wasm.mjs)는 원문 수정과
field별 1–3 gram FTS 갱신을 한 transaction에 넣고 tenant 범위에서 검증한 결과를
페이지로 반환합니다. 모든 원문 쓰기가 이 갱신 경로를 사용해야 합니다. 관리형 `SourceIndex`는
등록된 writer와 trigger로 갱신합니다. 기존 substring 인덱스를 사용할 때는 그
표현의 필요조건을 검증합니다. 인덱스 동기화를 확인할 수 없으면 해당 권한 범위의
원문을 직접 검증합니다.

`kfind-sqlite`의 Cargo dependency는 게시되지 않은 workspace crate인 `kfind`를
참조합니다. Git 소비자는 두 crate를 같은 revision으로 고정합니다. npm 소비자는
후보 조회 API가 들어 있는 패키지 빌드를 사용하며, SQLite 드라이버는 애플리케이션이
선택합니다.

- [Node.js SQLite API](https://nodejs.org/api/sqlite.html)
- [SQLite loadable extension](https://sqlite.org/loadext.html)

- [외부 인덱스 조회 계약](retrieval.md)
