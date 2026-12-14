# 문서 검색과 SDK 통합 측정

macOS 26.6.2 arm64, Rust 1.97.0, wasm-pack 0.15.0, Node 26.15.0, npm 11.21.3에서
v2.2.0 16b2c3ee33968076092061e9e473ad3b6e46266a와 비교했다.
SQLite와 패키지는 e115f28a1ae34d6b133e079f5c7acb9d04be5f9f,
PostgreSQL은 f1dce52987a04d8b9d59cb489fa8f5d1841e98c7이다.
각각 v23-base, v23-integrated, v23-office 경로에 준비했다.
두 후보의 차이는 [관형형 검증](2026-12-14-precise-prefix.md),
[학습자 평가](2026-12-14-recall-residuals.md)와 [Office 위치](2026-12-14-documents.md)다.

## PostgreSQL

Docker의 PostgreSQL 15.14, pg 8.23.1, 로컬 TCP로 1,000행을 읽었다.
읽기 전용 반복 가능 읽기 트랜잭션에서 128행씩 가져왔다. 매처를 준비한 뒤
커서 선언부터 소비와 커서 종료까지 측정했다. DB는 각 클라이언트 query 호출의
왕복 시간 합이고 전체에 포함된다. 첫 일치에는 첫 FETCH와 결과 소비 대기가 포함된다.
세 경로의 시작 순서를 한 칸씩 바꾸며 매회 새 프로세스에서 예열 1회 뒤 5회 측정했다.
표는 중앙/최소/최대다.

| 경로 | 첫 일치 ms | DB ms | 전체 ms | 최대 RSS KiB |
| --- | --- | --- | --- | --- |
| v2.2.0 | 17.44/16.49/19.14 | 16.10/15.07/17.24 | 86.07/83.21/90.91 | 156896/152624/163216 |
| 기본 | 17.61/16.26/19.45 | 17.21/14.47/19.71 | 88.33/85.22/90.96 | 156512/156016/158320 |
| 배치 | 20.06/17.80/21.94 | 14.00/9.42/17.29 | 47.93/43.84/51.15 | 155056/151696/159920 |

기본 전체는 +2.63%, 배치 전체는 −44.31%, 배치 첫 일치는 +15.02%다.
원문 순서와 완료 상태를 확인했다. 1,000개 일치를 연결한 JSON SHA-256은 세 경로 모두
96e5f0abbb3f97aae5893de30f17336c888d2fca7d5e8422af4434eebf7ad601이다.
[메모리 입력](2026-12-14-async-input-batch.md)과 달리 이 수치에는 DB 비용이 포함된다.

각 트리에서 `scripts/build-npm-package.sh`를 실행한다. 상위 디렉터리 target에
다음 v23-cursor.mjs를 준비하고 target/pg에 pg 모듈을 설치한 환경에서
`node target/v23-cursor.mjs v23-base single`, `node target/v23-cursor.mjs v23-office single`,
`node target/v23-cursor.mjs v23-office batch`를 사용한다.

```js
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { connect, stream } from "./v23-office/tools/postgres/client.mjs";
const {compileAsync, postgresSearchAsync} = await import("./"+process.argv[2]+"/packages/kfind/node.js");
const db = await connect();
const matcher = await compileAsync("API", {mode:"literal"});
try {
  const search = await postgresSearchAsync(matcher,["body"],0,{scope:"raw"});
  await db.query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY");
  const sql = "SELECT i AS id, 'API 문서 ' || i AS body FROM generate_series(0,999) i ORDER BY i";
  const digest=createHash("sha256");
  let count=0,first,dbMs=0;
  const client = { async query(...args) {
    const now=performance.now();
    const result=await db.query(...args);
    dbMs+=performance.now()-now;
    return result;
  }};
  const start=performance.now();
  const rows=stream(client,sql,[],undefined,128);
  const result=await search.visitMatchesAsync(rows,1001,(row,field,hit)=>{
    first??=performance.now()-start;
    assert.equal(row.id,count++);
    assert.equal(field,"body");
    digest.update(JSON.stringify(hit));
  },process.argv[3]==="batch"?{inputCount:64,inputBytes:1048576}:undefined);
  const total=performance.now()-start;
  assert.equal(count,1000);
  assert.equal(result.exhausted,true);
  assert.equal(result.documents,1000);
  assert.deepEqual([...result.verification],["complete"]);
  console.log(JSON.stringify({first,dbMs,total,hash:digest.digest("hex"),rss:process.resourceUsage().maxRSS}));
}finally{
  matcher.free();
  await db.query("ROLLBACK");
  await db.end();
}
```

## SQLite

`cargo build --release --locked -p kfind-sqlite --features bundled --example compare`와
`KFIND_SQLITE_BENCH_COMPONENT=성분사전 target/release/examples/compare 경로명 512 1 2 새DB파일`을
사용했다. 입력 data/fixtures/morphology_cases.tsv의 SHA-256은
ff4c141f45b5c09cbec478622ffbb84775225c0d4e3edf230fce4aa3a305f553이다.
경로별로 매회 새 DB를 만들고 양쪽 순서를 교대했다. 첫 회 예열 뒤 5회 측정했다.
각 실행에서 질의별 두 번째 searchNs를 8개 합산한 중앙/최소/최대 ms다.

| 경로 | v2.2.0 | 통합 | 중앙값 변화 |
| --- | --- | --- | --- |
| Direct | 2.502/2.481/2.516 | 2.511/2.485/2.528 | +0.36% |
| Udf | 9.435/9.424/9.481 | 9.458/9.358/9.567 | +0.24% |
| Trigram | 18.333/18.063/18.479 | 18.321/18.201/20.190 | −0.07% |
| EncodedFts | 7.865/7.834/8.074 | 7.887/7.847/7.920 | +0.28% |
| Postings | 8.622/8.538/9.514 | 8.414/8.375/8.549 | −2.41% |
| Hybrid | 8.498/8.467/8.508 | 8.490/8.446/8.637 | −0.09% |

각 경로에서 전체 검색과 행 ID·일치 수가 같았다. 두 판본 간 경로별 후보 문서 수도
같았다. 질의 순서대로 242, 496, 16, 2, 45, 12, 208, 2개 문서에 적중했다.

## 통사 관계 확인 모드

e115f28a1에서 [한국어 GSD](2026-12-14-gsd-dependencies.md)의 4,230쌍을 같은 명령으로
재생했다. 가능 모드로 선택한 뒤 확인된 일치만 센 결과는 기존 표와 같았다.
이번에는 평가기에서 `include_undetermined`를 false로 바꿔 확인 모드를 직접 실행했다.
CLI에 최대 32행을 전달하고, 종료 1과 `Error: "Verification"`이 함께 나타나면
정상 출력된 ID 바로 다음 한 건을 미완료로 기록하고 다음 행부터 재개했다.
다른 오류는 평가 실패로 처리했다. 입력 순서와 각 응답 ID를 대조했다.

주어 양성 35·음성 63건과 목적어 양성 106·음성 125건에서 검증이 끝나지 않았다.
완료율은 3,901/4,230(92.22%)이다. 전체 행은 미완료를 반환 없음으로 집계한다.
완료 행은 미완료 329건을 분모에서 뺐다. 음성의 미완료를 문법적 위반으로 볼 수 없다.
수치는 TP/FP/TN/FN과 P/R/F1(%)이다. 독립 검수와 계약 보정은 각각 0건이다.

| 대상 | raw | raw P/R/F1 | 계약 | 계약 P/R/F1 |
| --- | --- | --- | --- | --- |
| 주어 전체 | 318/25/915/104 | 92.71/75.36/83.14 | 318/25/915/104 | 92.71/75.36/83.14 |
| 목적어 전체 | 922/53/1743/150 | 94.56/86.01/90.08 | 922/53/1743/150 | 94.56/86.01/90.08 |
| 전체 | 1240/78/2658/254 | 94.08/83.00/88.19 | 1240/78/2658/254 | 94.08/83.00/88.19 |
| 주어 완료 | 318/25/852/69 | 92.71/82.17/87.12 | 318/25/852/69 | 92.71/82.17/87.12 |
| 목적어 완료 | 922/53/1618/44 | 94.56/95.45/95.00 | 922/53/1618/44 | 94.56/95.45/95.00 |
| 완료 | 1240/78/2470/113 | 94.08/91.65/92.85 | 1240/78/2470/113 | 94.08/91.65/92.85 |

확인 모드에서는 미판정 경로를 제거한 뒤 비중첩 범위를 선택한다. 따라서 가능 모드에서
이미 선택한 결과의 판정만 필터링할 때와 다른 범위가 남을 수 있다.

## 배포 크기

두 트리에서 `cargo build --locked --release -p kfind-cli --bin kfind`와 각 packages/kfind,
packages/contextual의 `npm pack --dry-run --json`을 실행했다. 비교 단위는 바이트다.
npm은 size, WASM은 generated/kfind_bg.wasm 기준이다. 릴리스 태그를 다시 빌드했다.
두 판본의 배포 리소스와 비교에 사용한 공통 리소스는 아래 SHA-256이 모두 같았다.

| 산출물 | v2.2.0 | 통합 | 변화 |
| --- | --- | --- | --- |
| Native CLI | 15351488 | 15377536 | +0.17% |
| Core WASM | 4048639 | 3995106 | −1.32% |
| Contextual WASM | 4088542 | 4035010 | −1.31% |
| @kfind/kfind | 15025249 | 15028520 | +0.02% |
| @kfind/contextual | 1405237 | 1404386 | −0.06% |

@kfind/kfind의 shasum은 f3f4419ba57044f7038c26ccf5326fa9f04328b4와
83d3e0b9fa8c7ac479f984b439928af054770be5, @kfind/contextual은
1ed0c6f835e2f73dc5bd7e05cd7f7edaf664ff62와 00ee80277f9862a587116fb8ba46140fc37d0d03이다.
별도 kfind-documents는 f1dce5298에서 9,085,840바이트다.

| 리소스 | SHA-256 |
| --- | --- |
| full-pos.bin | 83dbefd455b04d9e8a00e059f34711ec6e31cfb9dcf4f48a72f27c12654a94d0 |
| krdict.kfpf | 3416d1f17761dc0d8a5c8215dc0890257553b73abcefbd5af3959173f13b4e83 |
| morphology-component-compact.kfc | 790342e9b454f7f408d34f46aace3d2a902e58c9d811036a04c1ece3f89b2a94 |
| predicates.enriched.tsv | c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03 |
