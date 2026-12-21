# @kfind/kfind

WebAssembly로 실행되는 JavaScript·TypeScript용 한국어 표제어 검색
패키지입니다.

`v:걷다`는 ‘길을 걸었다’와 ‘돈을 걸었다’에서 모두 ‘걸었다’를 찾습니다.
목적어의 뜻으로 문법적으로 가능한 활용을 제외하지 않습니다.

소스에서 빌드할 때는 [설치 안내](https://kfind.pages.dev/guide/installation#npm-installation)에
따라 빈 디렉터리에 패키지를 만든 뒤 사용할 프로젝트에서 `npm install "$pack_dir"/kfind-kfind-*.tgz`로 설치합니다.

브라우저는 검색 자료의 전송이나 본문 읽기에서 `TypeError`가 발생하면 HTTP 캐시를
거치지 않고 한 번 재시도합니다. HTTP 오류와 취소는 바로 전달합니다.

프로필은 `await createKfind({ resourceProfile: "standard" })`로 선택합니다.
`minimal`은 내장 자료만 쓰며 성분이 필요한 질의는 오류를 반환합니다.
`standard`는 전체 품사·보강 용언·성분을, `full`은 술어 프레임까지 질의에 따라
읽고 배포 해시를 확인합니다. `engine.resourceStatus()`로 선택값과 적재 목록을 확인합니다.

Node.js와 브라우저의 `createKfind()`는 검색 자료를 읽기 전에 엔진을 반환합니다.
상세 근거를 요청하면 원형별로 어미의 UTF-16 범위를 읽을 수 있습니다. 같은 음절을 공유하는
범위는 한 번만 표시합니다. 경계를 확인하지 못한 경우에는 전체 일치를 사용합니다.

```js
const text = "😀 걸으셨다";
const result = await engine.search(text, "v:걷다", { morphology: true });
const hit = result.matches[0];
const { coordinates } = hit.atoms[0].origins[0].morphology;
const points = [...coordinates.prefinals, coordinates.ending];
const spans = points.some(p => !p?.range) ? [hit] : points.map(p => p.range);
const unique = new Map(spans.map(s => [s.start + "-" + s.end, s]));
for (const s of unique.values()) console.log(text.slice(s.start, s.end));
```

`await engine.search()`와 `await engine.compile()`은 질의에 필요한 자료를 자동으로
준비합니다. Literal 검색은 검색 자료를 읽지 않습니다. 같은 엔진에서 여러 질의가
필요로 하는 자료는 한 번 읽고 검증합니다. 준비한 매처는 동기로 검색합니다.
`engine.free()`는 진행 중인 자료 읽기와 질의 준비를 취소합니다. 반환된 매처는
`matcher.free()`를 호출할 때까지 사용할 수 있습니다.

## 명시적 관계

```js
const matcher = await engine.compile("n:평가 v:마감되다", {
  relations: { links: [[0, 1, "subject"]], policy: "confirmed" },
});
try {
  const result = matcher.search("평가가 마감되었다.");
  console.log(result.matches, result.progress);
} finally {
  matcher.free();
}
```

경로의 앞 위치와 뒤 위치를 0부터 셉니다. `confirmed`는 확인한 관계를 반환하며
`possible`은 미판정도 포함합니다. `relationConfirmed`와 `relationUncertainty`로
각 판정을 확인합니다. 완전한 Raw 영역을 입력하며 Fuzzy, Precise, 스트림 세션과의
조합은 오류입니다. 기본 영역당 작업 예산은 `workspaceBytes` 1 MiB와 `steps` 100,000입니다.
자원 한도에 도달하면 `progress.verification`을 확인합니다.

## 발생 위치와 분석 대안

`visitOccurrences(matcher, text, emit, { maxPendingMatches: 64 })`는 같은 시작점의
분석을 모아 `{ primary, alternatives }`를 전달합니다. Worker에서는
`await matcher.visitOccurrencesAsync(text, emit, options, flow)`를 사용합니다.
`occurrenceLimit`으로 발생 위치 수를 제한합니다. 분석 수 제한인 `limit`과 함께 쓰거나
같은 시작점의 분석이 `maxPendingMatches`를 초과하면 오류가 납니다.
묶음 전체가 Worker의 `batchBytes` 안에 들어가야 합니다. 검색이 끝나면
`verification`으로 검증이 완료됐는지 확인합니다.

한 입력에서 `details: true`로 얻은 `matches`에 `matchOccurrences(matches)`를 적용합니다.
각 항목의 `primaryIndex`와 `alternativeIndices`는 원래 배열을 가리킵니다.
`n:영화`로 `영화 를 봤다`를 Fuzzy 검색하면 대표 일치는 `영화`이며
`영화 를`의 조사 복구와 편집 범위는 대안 인덱스에서 확인할 수 있습니다.
검색 한도는 원래 일치 수에 적용되므로 모든 대안을 보려면 전체 결과를 전달하세요.

## 비동기 결과 처리

여러 질의를 처리할 때는 `await createAsyncKfind({ workers: 4, maxPendingRequests: 32, maxPendingBytes: 65536 })`로 엔진을 만들고
`await engine.compile(query, options, signal)`로 매처를 받습니다. 매처 하나가 Worker 하나를
점유하므로 사용 후 `finally`에서 `matcher.free()`를 호출합니다. 모든 Worker가 사용 중이면
요청 순서대로 기다립니다. 대기 요청 수나 대기 질의의 UTF-8 바이트 합이 한도를 넘으면
`RangeError`가 발생합니다. 검색 문서는 매처를 받은 뒤 전달합니다.
Worker보다 많은 질의를 동시에 처리할 때는 각 작업이 매처를 반환하도록 구성합니다.
`withMatcher`는 콜백이 끝나거나 오류가 발생하면 매처를 해제하고 Worker가 풀에
반환되거나 종료된 뒤 결과를 전달합니다. 콜백에서 먼저 `free()`를 호출해도
반환을 기다립니다.

```js
await Promise.all(["평가", "권한", "자료"].map(query =>
  engine.withMatcher(query, {}, matcher =>
    matcher.visitMatchesAsync(text, consume, {}, { signal }), signal)
));
```

Worker마다 WASM과 필요한 사전을 유지합니다. 대기 중 취소하면 해당 요청을 제거하고
실행 중 취소하면 해당 Worker를 종료합니다. 종료할 때 `await engine.free()`를 호출합니다.
브라우저에서 Worker 검색만 사용하면 메인 스레드의 WASM 초기화 비용을 아낄 수 있습니다.
메인 스레드용 엔진은 `createKfind()`를 호출할 때 불러옵니다.

`compileAsync`는 질의마다 Worker와 WASM을 준비합니다. 여러 문서를 한 매처에서
순차 처리하면 초기화 비용을 공유합니다. 브라우저는 모듈 Worker를 사용합니다.
Node.js에서는 내장 worker_threads를 사용합니다. 기본값은 공유 메모리가 있으면
`shared`, 없으면 `message`입니다. 풀의 `transport` 옵션이나 `compileAsync`의
네 번째 인수로 지정하고 풀과 매처의 `transport`에서 확인합니다.

| API | shared | message |
|---|---|---|
| createAsyncKfind, compileAsync, compile, withMatcher, free | 지원 | 지원 |
| visitMatchesAsync, visitBatchAsync, visitOccurrencesAsync | 지원 | 지원 |
| postgresPredicate, mysqlPredicate, mongoFilter, 비동기 DB 조회 | 지원 | 지원 |
| visitStreamAsync, visitByteStreamAsync | 지원 | 호출 시 오류 |

message는 한 배치를 소비한 뒤 다음 전송을 요청합니다. Literal은 주석 전용 범위를
제외하고 문서별 검색 위치를 유지합니다. 형태와 주석 검색은 WebAssembly JSPI로
같은 위치에서 재개합니다. JSPI가 없는 환경에서는 배치마다 앞부분을 다시 검사할 수
있으므로 조밀한 결과에는 큰 배치나 shared 전송을 권장합니다.
범위는 원문 UTF-16 단위입니다.

```js
import { compileAsync } from "@kfind/kfind";
import { once } from "node:events";

const controller = new AbortController();
const matcher = await compileAsync("영화", { fuzzy: true }, controller.signal);
try {
  const result = await matcher.visitMatchesAsync(
    "영화 를 봤다",
    async (hit) => {
      if (!process.stdout.write(JSON.stringify(hit) + "\n"))
        await once(process.stdout, "drain", { signal: controller.signal });
    },
    { scope: "raw", details: true },
    { signal: controller.signal, batchSize: 64, batchBytes: 65536 },
  );
  console.error(result.consumed, result.progress);
} finally {
  matcher.free();
}
```

기본 배치는 최대 256건, 개별 JSON의 UTF-8 합계 256 KiB입니다. 하나가 한도를
넘으면 RangeError가 발생합니다. 소비자가 false를 반환하면 `stopped`가 참입니다.
엔진의 `progress.enumeration`은 이미 완료된 마지막 배치에서 complete일 수 있습니다.
취소하려면 `controller.abort()`를 호출합니다. 취소와 콜백 오류는 요청을 거절하고
Worker를 종료합니다. 실행 중인 쓰기 작업에도 같은 신호를 전달하세요.

여러 짧은 문자열은 `matcher.visitBatchAsync(texts, (index, hit) => consume(index, hit), source, flow)`로
한 번에 보낼 수 있습니다. `flow`에 `inputCount`와 `inputBytes`를 지정하세요.
배열 길이나 UTF-8 바이트 합이 한도를 넘으면 전송 전에 RangeError가 발생합니다.
입력별 좌표는 0에서 시작합니다. `progress` 배열은 검색을 시작한 입력 순서입니다.
소비자가 중단하면 이미 검색한 입력의 일치도 일부만 전달될 수 있습니다.

## 추출 문서 검색

`kfind-documents --extract report.docx`의 출력이나 Rust의 `Document`를 JSON으로
직렬화한 값을 읽어서 사용합니다. 각 영역을 따로 검색하며 일치 좌표는 해당 영역의
UTF-16 코드 단위입니다. 콜백이 `false`를 반환하면 다음 영역으로 넘어가기 전에 멈춥니다.

```js
const matcher = await engine.compile("평가");
try {
  const status = engine.visitDocument(document, matcher, ({ id, region, location, match }) => {
    console.log(id, region, location, match.start, match.end);
  });
  console.log(status.complete, status.progress);
} finally {
  matcher.free();
}
```

## MySQL과 MongoDB

`mysqlSearch`와 `mongoSearch`는 동기 방문자를, `mysqlSearchAsync`와 `mongoSearchAsync`는 Worker 배치를 제공합니다. 후보 조건과 접근 조건은 AND로 결합합니다.

[MySQL](https://github.com/kfind-project/kfind/blob/main/docs/mysql.md) · [MongoDB](https://github.com/kfind-project/kfind/blob/main/docs/mongodb.md)

## PostgreSQL

조회 전에 정책을 만듭니다. 같은 스냅샷에서 `lastVerified` 다음 키부터 다시 조회합니다. `exhausted`가 거짓이면 `reason`과 `verification`을 확인합니다. 예산에는 탈락 행의 UTF-8 바이트도 포함되며 일치 좌표는 UTF-16 단위입니다.

```js
const search = postgresSearch(matcher, ["body"], 1);
const visit = search.withPolicy({
  allowFullScan: false,
  maxCandidateDocuments: 10000,
  maxCandidateBytes: 64 * 1024 * 1024,
  timeoutMs: 500,
});
const page = await visit(rows, 100, row => row.id, (row, name, hit) => {
  console.log(row.id, name, hit.start, hit.end);
});
```

Native CLI 관계 검색에서는 `--json`을 `--relation` 앞뒤에 쓸 수 있습니다. 관계 좌표는 물리 행 기준 UTF-8 바이트입니다.

비동기 매처는 `await postgresSearchAsync(matcher, ["body"])`로 후보 조건을 준비합니다.
`visitMatchesAsync(rows, limit, emit, flow)`에서 비동기 콜백이 끝날 때까지 기다립니다.
문서 중간에서 중단하면 `reason`이 `consumer-stop`이고 해당 문서부터 다시 읽습니다.
여러 행을 함께 보내려면 `flow`에 예를 들어 `{ inputCount: 64, inputBytes: 1048576 }`을
지정합니다. 선택한 열마다 한 칸을 사용하며 null도 한 칸을 차지합니다.
한 행 전체가 두 한도 안에 들어가야 합니다. 바이트 합을 확인하려고 다음 행 하나를
미리 읽을 수 있으므로 반복자는 각 행을 독립된 객체로 전달해야 합니다.

PostgreSQL의 기존 질의에 `postgresSearch(matcher, ["body"], bound, { scope: "raw" })`의
`sql`과 `parameters`를 결합하면 `page`로 정렬된 행을 검증할 수 있습니다.
`bound`는 앞에서 바인딩한 값의 개수입니다.
[PostgreSQL 사용 가이드](https://github.com/kfind-project/kfind/blob/main/docs/postgres.md)

```js
import { createKfind } from "@kfind/kfind";

const engine = await createKfind();
try {
  const text = "길을 걸어 갔다.";
  const result = await engine.search(text, "걷다");
  for (const match of result.matches) {
    console.log(text.slice(match.start, match.end));
  }
} finally {
  engine.free();
}
```

`matcher.searchFirst(text)`는 첫 일치까지 검색합니다. `matcher.visitMatches(text, emit)`는
일치를 순서대로 전달하며 콜백이 `false`를 반환하면 멈춥니다. 모든 메서드가 준비한 복구와
정밀 검증 정책을 적용합니다.

### 비동기 원문 입력

한 문서를 여러 조각으로 읽을 때는 매처의 `visitStreamAsync`에 문자열을 생성하는
AsyncIterable을 전달합니다. Node.js 파일 스트림은 인코딩을 지정하고 브라우저의 바이트
스트림은 `TextDecoderStream`으로 디코딩합니다. 조각은 유니코드 문자 경계에서 끝나야 합니다.

```js
import { createReadStream } from "node:fs";
import { compileAsync } from "@kfind/kfind";

const matcher = await compileAsync("평가");
try {
  const report = await matcher.visitStreamAsync(
    createReadStream("report.txt", { encoding: "utf8" }),
    (match) => console.log(match.start, match.end),
    { scope: "raw" },
    { workspaceBytes: 1024 * 1024 },
  );
  console.log(report.inputExhausted, report.progress);
} finally {
  matcher.free();
}
```

입력 요청은 현재 조각의 출력 배치 소비가 끝나면 재개합니다. 동일한 세션에서
전체 원문의 UTF-16 위치를 유지합니다. `workspaceBytes`는 미확정 입력과 다음 조각의
UTF-8 합계에 적용합니다. `inputExhausted`는 입력 끝의 관측 여부이며 결과 소비와 검증
상태는 `stopped`, `progress`로 확인합니다. 세션 오류나 취소 시 매처가 종료됩니다.
Node.js에서는 `flow.replayBytes`를 지정하면 Markdown 참조의 재탐색에 임시 파일을 사용합니다.
미확정 접두부와 이후 조각만 UTF-8로 저장합니다. 전용 파일을 생성하고 원문을 쓰기 전에
삭제를 요청합니다. 재탐색에 필요한 예산이 없거나 부족한 경우와 브라우저에서 재탐색이
필요한 경우에는 RangeError가 발생합니다.

`visitByteStreamAsync`는 Node.js Readable과 브라우저의 비동기 순회 가능한
ReadableStream 등에서 Uint8Array 또는 Buffer를 받습니다.

```js
await matcher.visitByteStreamAsync(response.body, consume, { scope: "raw" }, {
  workspaceBytes: 1024 * 1024,
  encoding: "utf-8",
});
```

기본 `auto`는 BOM이 있으면 UTF-8·UTF-16LE·UTF-16BE를 선택하고 나머지는 UTF-8로
읽습니다. BOM 없는 UTF-16은 바이트 순서를 지정하고 CP949는 `cp949`나 `euc-kr`로
지정합니다. Node.js는 CLI 디코더를, 브라우저는 TextDecoder의 euc-kr 지원을 사용합니다.
첫 16바이트에서 바이너리 헤더를 검사합니다. 잘못된 인코딩이나 디코딩된 NUL을 만나면
요청을 거절합니다. 이미 전달한 결과는 유지됩니다. 범위는 BOM을 제거한 문자열에서
UTF-16 단위로 셉니다.

### 동기 세션

`matcher.session(workspaceBytes, options)`는 입력 하나의 점진 검색을 준비합니다.
`session.push(text, eof, emit)`에 유니코드 문자 경계에서 디코딩한 문자열을 차례로 전달합니다.
콜백은 절대 UTF-16 범위가 담긴 일치, 표면형, 행, 열을 받습니다. 마지막 호출에서
`eof`를 참으로 지정하고 반환된 검증 상태를 확인합니다. 콜백이 `false`를 반환하거나
개수 제한에 도달하면 열거가 끝납니다. 사용 후 `session.free()`를 호출합니다.
미확정 입력(`session.pendingBytes`)과 새 조각의 UTF-8 크기 합이 작업 공간을 넘으면 오류가 발생합니다.
전체 입력의 UTF-16 위치와 행·열은 JavaScript의 안전한 정수 범위까지 누적합니다.
입력 창 초과나 콜백 예외로 종료된 세션은 다시 사용할 수 없습니다.
Markdown 참조를 위해 재탐색을 지원하는 호스트는 각 호출 뒤 `session.takeReplayPrefix()`를
확인합니다. 문자열이 반환되면 그 접두부와 이후 입력을 저장합니다. 저장한 전체 구간을
`session.scanReferences(text, eof)`로 나눠 전달한 뒤 같은 내용을 `push`로 다시 보냅니다.

여러 atom 중 하나를 찾으려면 `|`를 사용합니다.

```js
const matcher = await engine.compile("v:걷다|n:사용자|n:검증");
```

대안에 공백 구를 넣거나 괄호로 묶을 수 있습니다. `engine.compile("(사과 | 배) 가격")`은 두 경로를 한 번의 검색으로 처리합니다. Literal 연산자는 escape하거나 인용합니다.

`compile`은 `mode`(`smart`, `exact`, `broad`, `literal`), `derived`, `maxGap`,
`fuzzy`, `fuzzyRecall`, `precise`를 받습니다. `search`에서는 입력 범위와 결과 제한도 지정할 수 있습니다.
`fuzzy: true`는 활용 오류, 반복 음절과 분리된 조사도 복구합니다.
`영화 를 봤다`에서 `영화`와 `영화 를`은 core가 같고 token이 달라 두 일치로 전달됩니다.
`limit: 1`은 첫 번째 표준 일치에서 멈춥니다. 구 검색은 같은 시작점에서 가장 긴 범위를 선택합니다.
`fuzzyRecall: true`는 같은 조사 연쇄가 붙은 고유 명사도 일반 명사의 오타 후보로 포함합니다.
예를 들어 `n:신발`에 `신팔을 만났다`도 일치할 수 있습니다.
반복 검색을 끝내면 `matcher.free()`를 호출합니다.

표기 복구 `fuzzy: true`는 Smart·Exact, 정밀 검증 `precise: true`는 Smart·Exact·Broad에
적용합니다. 지원 범위가 겹치는 질의에서는 두 옵션을 함께 쓸 수 있습니다. Literal에서
형태 옵션을 요청하거나 Broad에서 Fuzzy를 요청하면 컴파일 오류를 반환합니다.
복구한 결과의 `recovered`는 `true`입니다. `details: true`는 형태 출처, 원문의 복구 편집과
정밀 검증에서 관찰한 해석을 반환합니다.
정밀 검증은 복구 여부와 관계없이 원문의 구 간격 안에서 확인한 독립 문장 경계를 넘는 연결을 제외합니다.
관형절의 논항이나 주제의 소속이 모호한 경우에는 일치를 유지합니다.
괄호 대안의 match에는 선택된 원본 쿼리 atom 번호가 `queryAtomIndices`에 들어갑니다.

`matcher.search(source, { scope: "text" })`는 Markdown 표시 텍스트를 검색하고
원문의 UTF-16 좌표를 반환합니다. `scope: "comments"`는 주석을 검색하며 `extension`으로
확장자를 지정할 수 있습니다. 불연속 범위는 `fragments` 및 atom의 `coreFragments`,
`tokenFragments`에 들어갑니다. `progress.enumeration`은 열거가 끝났는지, 제한에
닿았는지 또는 콜백에서 중단했는지 표시합니다. `progress.verification`은 지금까지 적용한
검증의 상태입니다.

일치 좌표는 UTF-16 코드 단위이며 `String.prototype.slice`에 바로 사용할 수 있습니다.
직접 리소스를 조립하거나 개별 분석을 조사하는 바인딩은 `@kfind/kfind/expert`에서 제공합니다.
Node.js CommonJS에서는 `await import("@kfind/kfind")`로 기본 API를 가져오거나
`require("@kfind/kfind/expert")`로 리소스 바인딩을 가져옵니다.

패키지는 Node.js 20 이상에서 `kfind` 실행 파일도 제공합니다.

```sh
npm exec -- kfind 걷다 README.md
npm exec -- kfind --exact --json v:걷다 src
npm exec -- kfind 'v:걷다|n:사용자' src
```

경로가 없으면 TTY에서는 현재 디렉터리를, pipe에서는 표준 입력을 검색합니다.
`--exact`, `--broad`, `--derived`, `--max-gap`,
`--literal`, `--fuzzy`, `--fuzzy-recall`, `--precise`, `--text`, `--comments`, `--raw`, `--json`을 사용할 수
있습니다. npm CLI는 파일을 재귀 순회하고 검색 정책에 필요한 패키지 리소스를 사용합니다.
표준 입력을 먼저 검색하고 파일은 절대 경로 순서로 한 번씩 검색합니다.
한 디렉터리의 이름 목록이 크면 정렬에 임시 저장 공간을 사용합니다.
읽거나 디코딩할 수 없는 입력의 경로를 표준 오류에 출력하고 나머지 입력을 검색합니다.
입력 오류가 하나라도 있으면 종료 코드는 2입니다.
파일과 stdin에 `--encoding auto|utf-8|utf-16le|utf-16be|cp949`를 지정할 수 있으며,
`euc-kr`와 `windows-949`는 `cp949`의 별칭입니다. 기본 `auto`는 BOM과 첫 비 ASCII 문자를
판별하고 UTF-8을 우선합니다. 긴 ASCII 접두부 뒤의 CP949 한글도 판별합니다.
UTF-8 문자 경계가 맞지 않으면 최대 8 KiB의 접두부에서 CP949 한글 근거를 확인합니다.
판별에 필요한 한글 근거가 없는 레거시 파일은 인코딩을 명시합니다. 잘못된 바이트는 입력 오류입니다.
파일과 stdin의 처음 최대 512바이트에서 헤더와 제어 바이트를 검사해 바이너리를 제외합니다.
디렉터리에서는 조용히 건너뛰고 명시한 파일과 stdin은 경로를 알립니다. 모두 제외하면 종료 코드는 1입니다.
Worker는 파일과 stdin을 점진적으로 디코딩합니다. 인코딩을 판별하고 첫 구간의 NUL을
검사한 뒤 WASM이 검증을 마친 일치부터 출력합니다. 형태 검색의 입력 창은 256 MiB입니다.
Auto와 Text에서 Markdown 참조가 미확정인 긴 구간은 임시 파일로 저장해 다시 읽습니다.
참조 수집에는 별도의 16 MiB 파서 예산이 있습니다. 이 한도를 넘으면
`reference parser exceeds workspace`를 보고하고 해당 입력을 중단합니다.
첫 쓰기 전에 파일 삭제를 요청합니다. Windows에서는 마지막 핸들이 닫힐 때까지 파일이
보일 수 있습니다. 삭제 요청 전에 강제 종료되면 빈 파일이 남을 수 있습니다.
임시 파일을 만들거나 삭제를 요청하거나 읽고 쓰는 데 실패하면 입력 오류로 처리합니다.
구조나 문맥이 미확정인 구간이 입력 창을 넘으면 해당 입력의 검색을 중단합니다.
뒤늦게 잘못된 바이트나 NUL이 발견되면 앞서 출력한 결과를 유지하고 진단을 씁니다.
일부 결과를 반환하고 중단한 실행은 종료 코드 2로 구분합니다. 나머지 파일은 계속 검색합니다.
출력 파이프가 가득 차면 소비를 기다리고,
소비자가 파이프를 닫으면 검색을 중단합니다. `--literal`의 물리 원문 검색은 파일과
stdin을 청크 단위로 처리하고 확정된 일치를 순서대로 출력합니다.
JSON의 `inputEncoding`은 선택한 입력 인코딩이며 `offsetUnit`은 `utf16-code-units`입니다.
범위는 BOM을 제외하고 CRLF를 보존한 디코딩된 원문을 기준으로 합니다. 출력은 UTF-8입니다.
형태 검색은 같은 한글의 NFC와 NFD 표기를 함께 찾습니다.

`--literal`은 공백과 기호를 포함한 질의 인수 전체를 원문 부분 문자열로 찾습니다.
JavaScript에서는 `await engine.compile(text, { mode: "literal" })`로 같은 검색을 준비합니다.

패키지는 다음 asset을 export합니다.

- `@kfind/kfind/assets`
- `@kfind/kfind/assets/full-pos.bin`
- `@kfind/kfind/assets/predicates.enriched.tsv`
- `@kfind/kfind/assets/morphology-component-compact.kfc`

## Asset 자체 서빙

형태 구성 요소 리소스는 `smart`가 원문 어절 내부의 같은 품사 성분 범위와 인접 어절의
구조를 검증할 때 사용하는 약 16.8 MiB의 색인입니다. Full POS 사전은 질의에 적용할 수 있는
표제어와 품사 분석을 제공하고, 보강 용언 TSV는 확인된 어간 교체와 파생 정보를 제공합니다.

### Browser SPA

Vite처럼 `new URL(relative, import.meta.url)`을 처리하는 browser bundler는
resolver export를 import하면 같은 package 버전의 asset을 content hash가 붙은 정적
파일로 출력합니다. SPA는 bundler가 만든 same-origin URL을 fetch해 resource bytes를
초기화할 수 있습니다. 해시가 바뀔 때 URL도 바뀌는 파일에는 장기 캐시를 허용하세요.
일반 브라우저와 Worker는 HTTP 캐시 정책을 따릅니다. 캐시에서 파일이 삭제되거나
서버가 `no-store`를 지정하면 다음 초기화 때 본문을 다시 받습니다.

```js
import { Kfind } from "@kfind/kfind/expert";
import { componentResourceFileUrl } from "@kfind/kfind/assets";

const response = await fetch(componentResourceFileUrl);
if (!response.ok) {
  throw new Error(`component resource: ${response.status}`);
}

const engine = Kfind.withResources({
  component: new Uint8Array(await response.arrayBuffer()),
});
```

### Node.js 서버

Node.js에서는 같은 export가 설치 package 내부의 `file:` URL을 반환합니다. 서버는
이 URL로 같은 버전의 asset을 직접 정적 서빙할 수 있습니다.

```js
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { componentResourceFileUrl } from "@kfind/kfind/assets";

const bytes = await readFile(componentResourceFileUrl);
const etag = '"' + createHash("sha256").update(bytes).digest("hex") + '"';

createServer((request, response) => {
  if (request.url !== "/morphology-component-compact.kfc") {
    response.writeHead(404).end();
    return;
  }

  if (request.method !== "GET" && request.method !== "HEAD") {
    response.writeHead(405, { Allow: "GET, HEAD" }).end();
    return;
  }
  response.setHeader("Cache-Control", "no-cache");
  response.setHeader("ETag", etag);
  const validators = request.headers["if-none-match"]?.split(",") ?? [];
  if (validators.some((value) => ["*", etag, "W/" + etag].includes(value.trim()))) {
    response.writeHead(304).end();
    return;
  }
  response.writeHead(200, {
    "Content-Length": bytes.length,
    "Content-Type": "application/octet-stream",
    "X-Content-Type-Options": "nosniff",
  });
  response.end(bytes);
}).listen(3000);
```

### HTTP 배포 계약

- Full POS와 KFC는 `application/octet-stream`, TSV는
  `text/tab-separated-values; charset=utf-8`로 응답하고
  `X-Content-Type-Options: nosniff`를 설정합니다.
- Content hash 또는 package version이 URL에 포함된 asset만
  `public, max-age=31536000, immutable`로 캐시합니다. 고정 URL은 `no-cache` 또는
  짧은 수명과 revalidation을 사용합니다.
- 다른 origin에서 서빙할 때는 실제 application origin을
  `Access-Control-Allow-Origin`에 명시합니다.
- Package upgrade에서는 JavaScript, WASM과 resource를 함께 배포합니다. Component
  header의 package version이 engine과 다르면 초기화를 거부합니다.

각 패키지 버전의 component resource header에는 같은 버전이 들어 있습니다. 다른
버전의 리소스를 읽으면 초기화 오류가 발생합니다. npm `prepack`은 게시 전에 WASM과
리소스를 다시 만들고 검증합니다. 애플리케이션은 배포한 패키지와 리소스의 버전을 함께 갱신합니다.

코드와 배포 asset의 라이선스는 `LICENSES.md`에 정리되어 있습니다. 패키지는
browser bundler와 Node.js ESM 환경에서 사용합니다.
