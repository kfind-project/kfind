# MySQL 원문 검색

MySQL 8.4.13, 8.0.46, 9.7.4의 InnoDB에서 연결과 VARCHAR·TEXT 계열을 utf8mb4로
맞춥니다. 기본 검색에는 기존 테이블과 읽기 권한만 필요합니다. 접근 가능한
행마다 후보 계획의 한 필드 전체 조건을 검사하고 필드 사이에는 OR를 적용합니다.
최종 일치와 위치는 같은 매처가 반환합니다. MariaDB 11.8.10에서도 기본
조건과 방문자를 별도로 검증했습니다.

```js
import { mysqlSearch } from "@kfind/kfind";

const search = mysqlSearch(matcher, ["title", "body"], 1, { scope: "raw" });
const [rows] = await connection.execute(
  "SELECT id,title,body FROM posts WHERE tenant=? AND " + search.sql + " ORDER BY id",
  [tenant, ...search.parameters],
);
const state = await search.page(rows, 20, (row, fields) => consume(row.id, fields));
```

세 번째 인자는 기존 바인딩 수입니다. 서버 prepared statement에서 각 물음표에
순서대로 바인딩합니다. 이진 LIKE와 ESCAPE '!'가 원문 바이트, NUL, 후행 공백,
역슬래시와 와일드카드를 구분합니다. 정규화와 대안 처리는 매처의 CandidatePlan을
따릅니다. 단일 컬럼 이름은 백틱으로 인용합니다. 별칭은 파생 테이블의 컬럼으로
노출하고 SELECT 결과 이름과 맞춥니다. NULL은 건너뛰고 빈 문자열은 검증합니다.
CHAR의 공백 처리, JSON, 바이너리와 숫자는 별도 스키마에서 검색할 문자열을
먼저 확정해야 합니다. 드라이버가 이미 문자열로 변환한 값의 원래 타입은
호출자가 확인합니다.

Rust의 `mysql::predicate(&plan, &fields, bound)`와
`mysql::Search::new(&matcher, options, &fields, bound)`는 연결 없이 동작합니다.
`predicate()`의 SQL과 값을 사용하고 `page` 또는 `visit_matches`에 키와
필드 순서대로 추출한 Option 문자열 벡터를 전달합니다.

## 읽기와 진행 상태

권한을 적용한 뷰 또는 기존 접근 조건을 괄호로 묶고 AND로 결합합니다.
한 연결의 읽기 전용 REPEATABLE READ에서 일반 SELECT를 사용합니다.
READ COMMITTED는 문장마다 다른 변경을 볼 수 있습니다. 복합 키는
`(rank,id) > (?,?) ORDER BY rank,id`처럼 NULL이 없는 키와 고유 키를 사용합니다.
DB의 LIMIT는 다음 후보 묶음 크기입니다. 마지막 후보 키로 계속 읽고
일치 문서 수는 검증 뒤에 셉니다.

JS의 `visitMatches(rows, documents, emit, signal, matchLimit)`는 동기 콜백을,
`await mysqlSearchAsync(worker, fields, bound, options)`의
`visitMatchesAsync(rows, documents, emit, flow, matchLimit)`는 Promise도 받습니다.
`flow`의 inputCount와 inputBytes는 한 문서 전체를 담을 수 있어야 합니다.
batchSize와 batchBytes는 출력 배치를 제한합니다. 소비가 끝난 뒤 다음 배치를 처리합니다.
reason은 exhausted, document-limit, match-limit, consumer-stop 중 하나입니다.
중간에 멈춘 문서는 완료 문서 수에서 빠지며 직전 완료 키 다음부터 다시 읽습니다.
verification과 presentationLimited를 함께 확인합니다. 취소와 오류는 예외로
전파됩니다. 호출자가 커서를 닫고 트랜잭션 종료 후 연결을 반환합니다.

## 후보 비용과 인덱스

노드·확장 항 각각 1,024개, 깊이 40, 앵커 하나 8 KiB, 전체 필드명과 앵커
합계 256 KiB, SQL 256 KiB, 바인딩 65,535개를 기준으로 조건을 만듭니다.
예산 초과 시 fallback에 사유를 기록하고 (TRUE)와 빈 바인딩을 반환합니다.
tenant와 정렬 키 인덱스는 접근 범위를 좁힙니다. 앞에 %가 오는 LIKE는
그 범위의 원문을 읽을 수 있습니다.

[InnoDB FULLTEXT](https://dev.mysql.com/doc/refman/8.4/en/innodb-fulltext-index.html)는
커밋 시 변경을 반영합니다. [ngram](https://dev.mysql.com/doc/refman/8.4/en/fulltext-search-ngram.html)의
토큰 크기, 공백과 불용어도 후보를 바꿉니다. 예를 들어 시험 테이블에서
`ALTER TABLE posts ADD FULLTEXT INDEX ft(body) WITH PARSER ngram`으로 구축한 뒤
`MATCH(body) AGAINST (? IN BOOLEAN MODE)`를 비교할 수 있습니다. 토큰 설정을
변경하면 인덱스를 다시 구축하고 검증합니다. 기본 후보는 읽기 시점의 원문으로 판단합니다.

[실행 예제](../tools/database/README.md)에서 prepared statement, 복합 키 페이지,
HTTP 응답과 취소, Rust의 비동기 연결을 확인할 수 있습니다.
