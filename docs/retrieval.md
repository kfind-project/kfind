# 외부 인덱스를 이용한 형태 검색

kfind는 질의를 분석해 활용형과 형태별 검색 경로를 준비합니다. 인덱스에는
원문 문자열이나 gram을 저장할 수 있습니다. 원문을 입력할 때 표제어를 추출하거나
품사를 태깅할 필요가 없습니다. 인덱스 문자열 포맷이 같으면 형태 사전과 규칙을
바꿔도 인덱스를 재구축할 필요가 없습니다.

## 후보 조회 정책과 재개

PostgreSQL·MySQL·MongoDB에서 조건을 준비한 뒤 DB 호출 전에 정책을 적용합니다.

```js
const search = postgresSearch(matcher, ["body"], 1)
const visit = search.withPolicy({
  allowFullScan: false, maxCandidateDocuments: 10000,
  maxCandidateBytes: 64 * 1024 * 1024, timeoutMs: 500
})
const page = await visit(rows, 100, row => row.id, (row, name, hit) => {
  console.log(row.id, name, hit)
})
```

`rows`는 권한 조건과 `search.sql`을 AND로 결합하고 기존 바인딩 뒤에
`search.parameters`를 붙여 조회합니다. 정책 함수는 한 검색 동안 재사용합니다.
`candidates.original`과 `effective`는 원래 조건과 변환된 조건을 구분합니다.
`fallback`은 조건을 전체로 완화한 이유입니다. `nodes`는 원래 그래프 노드 수,
`bindings`는 추가 바인딩 수, `anchorBytes`는 보장되는 앵커의 UTF-8 길이입니다.
제한 조건도 인덱스 사용 여부는 DB 실행 계획에서 확인합니다.

| 경로 | 정책 적용 | 재개 |
|---|---|---|
| Rust PostgreSQL·MySQL·MongoDB | `search.session::<Key>(policy)?`와 `session.page` | 같은 Peekable 유지 또는 last_verified 다음 키 |
| npm 동기·Worker 세 DB | `withPolicy`의 행 단위 방문, 동기 콜백 | 같은 스냅샷에서 lastVerified 다음 키 |
| SQLite | `search_with_budget` 또는 호출자 SQL 뒤 `verify_rows_with_budget` | 같은 읽기 트랜잭션의 last_verified 다음 ID |
| 기존 페이지와 일치 방문 | 호출자가 조회와 검증 예산 관리 | 각 커서 계약 적용 |

후보 수와 UTF-8 바이트는 탈락 행도 누적합니다. NULL은 0바이트입니다.
문서 수는 페이지별로 셉니다. 한도와 같은 행까지 검증하고 다음 행이 있으면
정지합니다. 시간은 정책 생성부터 행 경계에서 확인합니다. 커서 대기와 단일
WASM 호출 중에는 드라이버 제한 또는 Worker 취소를 사용합니다.
`exhausted`가 거짓이면 반환 사유와 검증 상태를 확인합니다. 소비자가 행 중간에
중지하면 해당 행은 재개할 때 다시 나오므로 행 단위로 출력을 확정합니다.
Worker가 열거를 마친 뒤 마지막 배치에서 중지해도 `consumer-stop`으로
반환합니다. 현재 행의 임시 출력을 버리고 `lastVerified`가 없으면 처음부터
재개합니다. 이미 외부에 기록한 출력은 호출자가 관리합니다.
`withPolicy` 콜백에서 신호를 취소하면 취소 사유로 실패합니다. 세 DB의
`visitMatches`와 `withPolicy`에서 Promise나 thenable을 반환하면 즉시 방문을
멈추고 TypeError를 전달합니다. 비동기 처리는 `visitMatchesAsync`에서 사용합니다.

후보 바이트 한도에서 이전 행과 현재 행의 앞 필드 비용을 뺀 잔여량을 사용합니다.
문자열의 UTF-16 길이 또는 변환 중 확인한 UTF-8 크기가 잔여량을 넘으면
그 행의 검증을 시작하지 않고 `candidate-bytes`를 반환합니다. 이 행은
`candidates`, `bytes`, `lastVerified`에 반영되지 않습니다.

### npm 방문 결과

| 경로 | documents | consumed와 reason | lastVerified | matchLimit |
|---|---|---|---|---|
| PostgreSQL 동기 | 중단 행 포함 | 열거 상태로 중단 표시 | 미제공 | 미제공 |
| MySQL·MongoDB 동기 | 완료한 적중 행 | 중단한 일치 포함, 중단 사유 | 미제공 | 지원 |
| 세 DB Worker 단건·배치 | 완료한 적중 행 | 중단한 일치 포함, 중단 사유 | 미제공 | MySQL·MongoDB |
| 세 DB withPolicy | 완료한 적중 행 | reason으로 중단 사유 제공 | 끝까지 검증한 마지막 행의 키 | 미제공 |

각 경로의 `verification`은 확인한 검증 상태의 집합입니다. `presentationLimited`는
표시가 제한된 결과가 하나라도 있으면 참입니다. 정책 방문에서 미적중 행도
검증을 마치면 재개 키가 갱신됩니다.

## 검색창의 기본 설정

검색창에서 받은 `사용자`, `권한 확인하다`, `API 요청`은 품사를 지정하지 않고
컴파일합니다. 기본 설정은 Smart 경계, Inflection 확장, NFC입니다. 입력한 표제어를
사전에서 찾고 활용 규칙을 적용해 검색할 형태를 생성합니다. 에이전트 자동화에서는
품사를 명시하고 Any를 사용하는 설정을 선택할 수 있습니다.

- Embedded core는 항상 포함되며 기본 어휘의 자동 품사 분석에 사용됩니다.
- Full POS는 기본 어휘 밖의 등재어와 품사 후보를 추가합니다. Enriched predicate는
  활용에 필요한 용언 메타데이터를 추가합니다.
- Component는 Smart 경계의 형태 결합과 구조 판정에 쓰입니다. 필요한 component가
  없으면 컴파일 오류를 반환합니다.
- 사용자 사전은 CLI의 `--user-lexicon`이나 Rust expert의 호출자 구성 `Lexicons`에서
  선택적으로 사용합니다. JavaScript의 공개 `withResources`에는 사용자 사전 필드가
  없습니다.

리소스는 배포한 kfind 버전에 맞추고 프로세스마다 초기화한 Engine을 재사용합니다.
Node.js와 브라우저는 `@kfind/kfind/assets`의 `fullPosFileUrl`,
`enrichedPredicatesFileUrl`, `componentResourceFileUrl`을 사용합니다.
Full POS를 포함한 npm 빌드에서는 세 asset을 같은 패키지에서 얻습니다.
브라우저에서는 bundler가 출력한 URL을 호출자가 명시적으로 요청합니다.
설치 용량과 초기화 비용은 [Untagged Smart 측정](benchmarks/2026-12-01-untagged-smart-retrieval.md)에
정리되어 있습니다.

## 후보 조회 계약

[PostgreSQL 어댑터](postgres.md)는 기존 text·varchar 열에서 후보를 조회하고
같은 행의 원문을 검증합니다.

공개 `SearchMatcher`는 Rust의 `candidate_plan(source_options)`과 JavaScript의
`candidatePlan(sourceOptions)`에서 같은 의미의 조건 그래프를 제공합니다. 검색에
사용할 `scope`를 함께 지정합니다. 형태 검색의 Raw 범위와 물리적 Literal 검색은
원문 앵커 조건을 사용합니다. Raw의 Precise도 같은 앵커를 사용합니다.
Raw Fuzzy 복합 질의는 복구하지 않는 Literal atom의 조건만 유지합니다.
필수 앵커가 없는 Fuzzy와 마크업이 앵커를 나눌 수 있는 형태 검색은 전체 조건을 반환합니다.
형태 분석 전용 expert 매처의 인자 없는 계획은 물리적 원문 검증에 적용합니다.

노드를 번호 순서대로 처리하면 각
`And`와 `Or`의 자식은 이미 처리한 노드입니다. 마지막에 root를 읽습니다.

| 조건 | 조회 의미 |
| --- | --- |
| All | 검색 대상 field 전체 |
| None | 빈 후보 집합 |
| Contains | 원문에 해당 UTF-8 byte열을 포함하는 field |
| And | 자식 조건의 교집합 |
| Or | 자식 조건의 합집합 |

백엔드는 각 조건의 의미를 만족하는 원문을 모두 회수해야 합니다. 더 많은 후보를
반환해도 됩니다. 정확한 고정 substring을 지원하면 직접 조회할 수 있습니다.
원문에서 추출한 gram 인덱스는 앵커에 포함된 gram 일부를 필요조건으로 사용할
수 있습니다. Query와 인덱싱에서 같은 인코딩을 사용합니다.

인덱스가 3-scalar gram만 제공하면 1–2 scalar 앵커는 전체로 완화해야 합니다.
공백·문장부호를 제거하는 tokenizer나 token prefix 검색은 임의의 원문 substring을
모두 회수할 수 있는 조건에서만 사용할 수 있습니다. Unicode 정규화, 대소문자 변환,
분석기 및 column 범위도 해당 조건의 완전성을 확인하는 데 포함됩니다. Canonical
모드의 일반 앵커는 NFC와 NFD를 각각 포함합니다. 호출자가 원문을 정규화해 matcher에
넘기면 일치 조건과 span이 달라질 수 있습니다.

지원하지 않는 자식은 전체로 완화합니다. 교집합에서는 나머지 조건을 적용할 수
있으며, 합집합에서는 전체로 전파됩니다. 백엔드가 OR를 실행하지 못하면 각각
조회해 호출자 쪽에서 ID를 합치거나 전체를 읽습니다. 쿼리 한도, 중단, 다음 페이지
실패 등으로 이 범위를 확보할 수 없으면 명시적으로 오류 또는 불완전을 반환합니다.

## 원문과 결과

한 field를 하나의 검색 단위로 취급하고 인덱스와 원문 저장소 사이에서 문서 ID·field
ID·revision을 연결합니다. 별개의 field를 이어 붙이면 원문에 없던 구가 일치할 수
있습니다. 후보를 검증할 때는 동일한 snapshot에 속하는 전체 field를 같은 matcher에
전달합니다. 청크 단위 조회는 앵커, 구 경계, 구조 문맥과 원문 좌표를 모두 보존할
수 있을 때 적용합니다.

원문이 인덱스보다 최신이면 후보에서 문서가 빠질 수 있습니다. 알려진 누락·변경분도
같은 snapshot에서 함께 스캔하거나, 인덱스가 반영한 snapshot을 검색하거나, 원문을
전체 스캔합니다. 조회한 ID의 revision 확인만으로 인덱스에 없는 새 ID를 검출할 수
없으므로 대상 범위의 인덱싱 완료 여부도 확인해야 합니다.

최종 결과는 기존 matcher의 원문 span과 provenance를 사용합니다. 구조 검증 불완전
진단은 실제 검증한 문서에 해당합니다. 조회의 완전성을 관찰할 때는 인덱스 동기화,
페이지 소진, 원문 누락 및 취소 여부를 따로 확인합니다.

후보는 문서 ID와 field ID로 중복을 제거합니다. 결과 수 제한은 형태 검증을 통과한
항목에 적용합니다. 후보 순위를 최종 순위로 쓸 수 있는 기준이 없다면 검증 후
정렬합니다. 동일 순위에서는 고유 ID를 tie-breaker로 쓰고 같은 snapshot에서 cursor를
재사용합니다.

## Rust

```rust
use kfind::{Engine, InputScope, ResourceBundle, SearchQueryOptions, SourceOptions};

let engine = Engine::with_resources(ResourceBundle {
    full_pos: Some(&full_pos_bytes),
    enriched_predicates: Some(&enriched_predicate_tsv),
    component: Some(component_bytes),
})?;
let matcher = engine.compile("권한 확인하다", SearchQueryOptions::default())?;
let options = SourceOptions { scope: InputScope::Raw, details: true, ..Default::default() };
let plan = matcher.candidate_plan(options);

// retrieve와 load는 caller가 정의하며 같은 snapshot을 공유합니다.
for id in index.retrieve(&plan, snapshot)? {
    let original = documents.load(id, snapshot)?;
    let result = matcher.search(&original, options);
    if !result.matches.is_empty() {
        results.push((id, result));
    }
}
```

`CandidatePlan::accepts`는 원문 bytes에서 조건을 평가하는 메모리 참조 구현입니다.
새 백엔드도 직접 matcher와 결과 문서, span, route, provenance가 일치하는지
대조할 수 있습니다. 짧은 앵커, NFD, 구와 활성 융합 지정사를 함께 검증합니다.

## JavaScript와 TypeScript

```ts
import { createKfind, type CandidatePlan, type SourceOptions } from "@kfind/kfind";

const engine = await createKfind();
try {
  const matcher = await engine.compile("권한 확인하다");
  try {
    const options: SourceOptions = { scope: "raw", details: true };
    const plan: CandidatePlan = matcher.candidatePlan(options);
    for await (const id of index.retrieve(plan, scope, snapshot)) {
      const document = await documents.load(id, scope, snapshot);
      const result = matcher.search(document.body, options);
      if (result.matches.length > 0) results.push({ id, result });
    }
  } finally {
    matcher.free();
  }
} finally {
  engine.free();
}
```

검색 계획의 `version`은 현재 1입니다. `contains.text`는 UTF-8로 인코딩할
앵커이고 결과 span은 JavaScript 원문의 UTF-16 기준입니다. Byte 인덱스를 쓸 때는
`TextEncoder`와 같이 원문·앵커에 동일한 인코더를 적용합니다.

- [SQLite 사용 가이드](sqlite.md)
- [외부 어댑터 검증 도구 및 실행 예제](../tools/retrieval-prototype/README.md)
- [PostgreSQL 후보 조회 실험 재현](../tools/retrieval-prototype/README.md)
