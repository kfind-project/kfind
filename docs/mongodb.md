# MongoDB 원문 검색

MongoDB 8.0.40과 9.0.9의 단일 노드 replica set에서 일반 컬렉션의 문자열을 검색합니다.
8.0.40 standalone에서는 쓰기가 없는 동안 일반 커서로 검색할 수 있습니다.
Node.js 공식 드라이버에 구조화된 필터를 전달합니다.

```js
import { mongoSearch } from "@kfind/kfind";

const search = mongoSearch(matcher, ["title", "content.summary", "sections.text", "tags"]);
const session = client.startSession({ snapshot: true });
try {
  const rows = collection.find({ $and: [access, search.filter] }, { session })
    .sort({ _id: 1 }).batchSize(64);
  try {
    await search.visitMatches(rows, 20, (row, path, hit) => consume(row._id, path, hit));
  } finally {
    await rows.close();
  }
} finally {
  await session.endSession();
}
```

## 경로와 위치

점은 중첩 객체의 경계입니다. 경로는 4,096바이트와 100단계 이내로 지정합니다.
빈 성분, 숫자 전용 성분, $, NUL, `__proto__`·prototype·constructor는 거부합니다.
실제 키에 점이 있으면 검색용 필드로 따로 노출합니다. JS는 자체 속성만 읽고
누락과 null을 건너뜁니다. 빈 문자열은 원문입니다. 문자열 배열과 객체 배열은
각 요소를 독립적으로 검증합니다. 연속 배열과 다른 타입을 만나면 오류를 냅니다.
`sections.2.text`는 세 번째 요소의 text입니다. 같은 문서의 두 필드나 배열 요소에
걸친 앵커는 후보를 늘릴 수 있습니다. 최종 phrase는 한 원문 안에서 판정합니다.
콜백은 BSON ID가 든 원래 문서와 필드별 UTF-16 좌표의 상세 일치를 받습니다.

Rust의 `mongodb::filter(&plan, &fields)`와 `mongodb::Search::new(&matcher, options, &fields)`의
`filter()`는 Query 트리를 제공합니다. 호출자가 각 노드를 BSON으로 옮기고
`page`, `visit_matches`에 선언 순서대로 문자열을 전달합니다. Rust에서 가변 길이
배열을 다룰 때는 각 원문에 매처를 직접 적용하고 키와 요소 위치를 보존합니다.

## 후보와 접근 범위

Contains는 PCRE 메타 문자를 이스케이프한 $regex입니다. 정규식 옵션과 시작
앵커를 추가하지 않습니다. All은 빈 필터, None은 항상 거짓인 $expr입니다.
NUL이나 [공통 표현 예산](mysql.md#후보-비용과-인덱스) 초과 시 전체 후보로
완화하고 fallback에 사유를 기록합니다. 항상 기존 권한 필터와 $and로 결합합니다.
[정규식 검색](https://www.mongodb.com/docs/manual/reference/operator/query/regex/)은
collation의 대소문자 동등성을 적용하지 않습니다. tenant와 정렬 키 인덱스의 효과는
실행 계획으로 확인합니다. $text는 토큰화하고 별도 gram 배열은 원문과 동시에
갱신해야 하므로 기본 후보에는 원문 문자열을 사용합니다.

## 세션과 비동기 처리

동일한 [snapshot](https://www.mongodb.com/docs/manual/reference/read-concern-snapshot/)이
필요하면 지원되는 배포에서 같은 세션을 사용합니다. 고정된 BSON 타입과 simple
collation에서 중복 없는 키를 정하고 `{ _id: { $gt: lastId } }`를 $and에 추가합니다.
동률이 있으면 정렬 키가 더 크거나 같은 값에서 _id가 더 큰 문서를 읽습니다.
세션 만료 시 새 snapshot에서 처음부터 다시 검증합니다.

`await mongoSearchAsync(worker, fields, options)`와 동기 어댑터는
[MySQL과 같은 방문자와 중단 상태](mysql.md#읽기와-진행-상태)를 제공합니다.
batchSize는 커서의 전송 단위입니다. 접근 필터, projection과 세션은 호출자가 소유합니다.

[실행 예제](../tools/database/README.md)에서 snapshot 세션, HTTP 응답과 취소,
Rust의 BSON 변환과 비동기 커서를 확인할 수 있습니다.
