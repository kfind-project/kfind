# Rust, JavaScript, Python과 C API

Python은 같은 배포본의 C ABI v1을 사용한다. 엔진은 프로필에 따라 질의에 필요한 자료를
검증해 적재한다. 매처와 UTF-8 JSON 버퍼는 각각 독립적으로 소유한다. 일치의 바이트 좌표는
원문 반개구간이며 Python은 문자열 인덱스도 제공한다. 열거와 검증 상태는 독립적으로 반환한다.
상태 번호와 포인터 계약은 [공개 헤더](../include/kfind.h)를 따른다.

C `kfind_count`와 Python `Matcher.count`는 일치를 하나씩 세고 결과 목록과 JSON을
만들지 않는다. `count`는 방문한 수, `matched`는 그 수가 양수인지 나타낸다.
`enumeration`, `verification`, `precision_profile`, `presentation_limited`는
일반 검색과 같은 상태다. C의 상태 문자열은 정적이며 프로필이 없으면 NULL이다.
Python은 같은 문자열과 None을 사용한다. `Matcher.is_match`는 limit 1로 집계한다.
첫 적중의 limited는 열거 중단이다. 검증 미완료는 정상 반환의 verification에
표시하고 실행 오류는 C 상태 코드와 Python 예외로 전달한다.
Python Summary 자체의 진릿값 검사는 TypeError를 발생시킨다. matched가 참이면
적중을 확인한 것이다. 미적중이나 전체 개수는 열거와 검증이 모두 complete일 때 확정한다.

C와 Python의 상세 결과는 primary와 alternatives 각각의 atoms[].origins에
analysis_index, rules, lemma, pos, fine_pos, source를 담는다. JavaScript는
analysisIndex, rulePath, lemma, pos, finePos, source를 사용한다. 세부 품사는
질의의 FinePos이며 원문 품사와 구별한다. 각 분석의 query_atom_indices가 가리키는
질의 단위에서 분석 번호를 조회한다. literal의 원형은 null이며 JavaScript에서는 생략한다.
C ABI v1 결과를 읽을 때 추가 속성을 허용한다.

검색 옵션 morphology는 details를 포함한다. 각 origin의 morphology에는 질의 활용 부류
alternation, 경로에서 확인된 appliedChanges와 순서가 있는 prefinals, ending, compound,
분석 대상 basis와 coverage를 제공한다. basis는 original 또는 corrected다.
coverage의 complete만 빈 목록을 부재로 확정한다. partial은 경로 일부만 확인한 상태,
not-collected는 수집하지 않은 상태, not-applicable은 해당하지 않는 상태다.
검색 모드와 자원 선택, 검색 완료 상태는 이 옵션과 독립적이다.

ending의 canonical은 규칙의 대표형이고 category는 문법 범주다. 선어말 어미와
관형형을 구별한다. compound의 position이 first이면 선행 성분 경로이며 whole이면
전체어에 대응하는 사전 후보다. first는 선행 원형, connective는 연결형, head는
연결형 뒤의 사전 성분이다. 여러 후보가 있으면 모두 유지한다. 뒤 용언 경로에
진입하면 앞 용언의 활용 수집을 끝내고 following-predicate를 기록한다. Precise에서
연속된 원문을 직접 검증한 경우 auxiliaries에 본용언(host)과 보조 용언(auxiliary)의
범위와 결합 근거를 담는다. 보조 원형을 확정할 수 없으면 partial이다.
reasons는 미확정 사유를 담는다. 범위는 JS에서 UTF-16, 네이티브 상세에서 UTF-8이다.

선택 근거는 해당 일치의 원형·규칙 경로에 귀속한다. 합성 항목의 evidence는 검증한
관계(verified)와 사전 후보(candidate)를 구분한다. coordinates는 해당 형태의
원문 범위와 exact, shared, unavailable 상태를 담는다. 교정문에서 원문으로
역변환할 수 없는 좌표는 생략한다. auxiliaries의 analyses는 결합에 맞는 후행
용언의 후보별 원형과 선어말·어말 어미를 담는다. 기존 ending은 문맥에서 관찰한
후행 어미 범주다. 검색 완료와 각 항목의 확인 수준은 별도로 판독한다.

좌표는 시작 포함·끝 제외다. JSON의 없는 값은 null이고 JS에서는 생략된다.
`coordinates.prefinals`는 `prefinals` 순서와 같으며 `coordinates.ending`은
대표형의 실제 표기를 가리킨다. 걸었다의 었·다는 각각 exact 3–6, 6–9이고
걸으셨다의 시·었은 모두 shared 6–9다. 공유 범위는 한 번만 강조한다.
불연속 원문(discontinuous), 교정 역변환 정보 부재(corrected-unmapped),
분절 미확정(unresolved-boundary)은 unavailable이며 전체 일치 또는 해당 조각을 사용한다.
문서 입력의 기준은 검색한 추출 텍스트다. 파일의 물리적 위치와 다를 수 있다.

합성의 firstStem, connection, headForm은 선행 어간·연결 어미·후행 활용부다.
dictionary-candidates는 경로 확인 전 사전 후보를 뜻한다. 예를 들어 모아쓰다 전체어의
모다·모으다는 각각 후보로 남는다. no-retained-compound-proof는 보존한 합성 근거가 없는 상태다.
following은 붙여 쓴 뒤 용언의 분석이다. following-predicate 이후의 어미는 숙주에
귀속하지 않는다. incomplete-rule-path는 어미 식별에 필요한 규칙이 부족한 경로다.
예를 들어 읽어봤다의 읽다는 연결형이고 뒤의 보다에 과거 표지가 있다.

Smart의 no-auxiliary-observation은 문맥 관계 미수집을 뜻한다. Precise의
auxiliaries에서 morphology-supported는 형태 결합을 확인한 경우다.
unresolved-negative-host는 명사와 경합하는 부정 숙주 후보로, 연결을 확정할 수 없다.
후행 분석이 문맥 어미와 맞지 않거나 원형을 특정할 수 없으면 auxiliary-lemma-unresolved,
복수 경로이면 competing-analyses다. 문맥 창 한도는 검색의 verification과 함께 확인한다.
결합의 존재로 부정 범위나 화자의 의도를 결정할 수 없다.

Rust에서 복구가 없는 연속 일치의 질의 단위 번호를 query_atom_indices로 구한 뒤
다음과 같이 각 origin을 조회한다. 복구된 단위에는 corrected 문자열과 true를 전달한다.

```rust
let links = matcher.auxiliary_links(text, atom);
if let Some(analysis) = matcher.analysis(index, origin.analysis_index) {
    let view = analysis.evidence(&origin.rule_path, &text[atom.token.clone()], false, &links);
    println!("{:?}", view.prefinals);
    let extended = analysis.located_evidence(
        &origin.rule_path, &text[atom.token.clone()], false, &links,
        atom.token.start, false, |range| text[range].to_owned(),
    );
    println!("{:?}", extended.coordinates);
}
```

상세 검색에 사용할 매처는 `matcher.with_morphology()`로 준비한다. 이 매처는 검증된 관계와
Precise의 문맥 관찰을 일치에 보존한다. C에서는 검색 옵션 JSON에 `{"morphology":true}`를
전달한다. Python의 [문자 인덱스 변환](../packages/python/README.md)과 JavaScript의
[강조 예제](../packages/kfind/README.md)는 같은 원문에 적용한다.

이 문서는 [kfind 기술 사양서](kfind.md)의 현행 규범적 계약이다.

## 0. 제품 계약

Node.js에서 Component 파일을 설치할 때 내장 crypto.hash를 사용할 수 있으면
WASM에 복사한 각 구간의 SHA-256을 이 함수로 계산한다. 그 밖의 환경에서는
Rust가 계산한다. 두 경로 모두 KFC 헤더의 구간별 해시와 내부 구조를 검사한다.

이 절은 뒤의 일반 설명보다 우선한다.

### 비동기 원문 스트림

`visitStreamAsync(chunks, emit, source, flow)`는 유니코드 문자 경계에서 나눈
문자열의 AsyncIterable을 한 SearchSession에서 검색한다. `flow.workspaceBytes`는
미확정 구간과 새 조각의 UTF-8 바이트 예산이다. 출력 배치 소비와 현재 조각의
검색을 마친 뒤 다음 조각을 요청한다. 원문 좌표는 문서 전체의 UTF-16 단위다.
반환값의 `inputExhausted`는 입력 종료를 읽었는지 표시한다. Node.js에서는
`flow.replayBytes`로 Markdown 재탐색에 쓸 임시 파일 바이트 예산을 지정한다.
재탐색이 필요한 시점부터 미확정 원문을 UTF-8로 보관한다. 예산이 없거나 부족한 경우,
브라우저에서 재탐색이 필요한 경우 RangeError를 전달한다.

`visitByteStreamAsync`는 Uint8Array 조각을 순서대로 디코딩한다. 기본 auto는 BOM으로
UTF-8과 UTF-16LE/BE를 선택하고 BOM이 없으면 UTF-8로 읽는다. CP949는 명시한다.
위치는 BOM을 제외한 문자열의 UTF-16 단위다. 디코딩 오류와 바이너리 입력은 거절한다.

### 명시적 통사 관계

`contextual-evidence`와 `robust`를 함께 켜면 `expert::MorphologyMatcher::find_relations`가
한 논리 영역, `Dependency` 목록, `RelationPolicy`, 후보 저장 바이트 예산, 탐색 단계 예산을
받는다. `Confirmed`는 관계를 확인한 일치, `Possible`은 미판정을 포함한 일치를 반환한다.
반환 경로에는 원문 UTF-8 범위와 질의 atom 인덱스, 분석 근거가 있다.
분석 창·그래프·필수 자료의 한계로 판단할 수 없을 때 확인 모드는 검증 오류를 반환한다.

### 비동기 일치 전달

JavaScript의 `compileAsync(query, options, signal)`는 전용 Worker에서 질의를 준비한다.
브라우저에서 메인 스레드용 WASM은 `createKfind()`를 호출할 때 불러온다.
Worker 검색만 사용할 때는 Worker가 직접 WASM을 초기화한다.
`await createAsyncKfind({ workers, maxPendingRequests, maxPendingBytes })`는 Worker를
필요할 때 만들고 각 Worker의 WASM 인스턴스와 사전을 재사용한다. 양의 정수로 지정한
Worker 수까지 `engine.compile(query, options, signal)`이 매처를 독점 배정받는다.
`engine.withMatcher(query, options, use, signal)`은 콜백 결과를 기다리고 성공·오류 시
매처를 해제하고 슬롯 반환 또는 종료가 끝난 뒤 결과나 오류를 전달한다. 콜백에서
먼저 동기 `free()`를 호출해도 같은 반환을 기다린다. 준비 실패 시에도 슬롯 종료를
기다린다. 신호는 대기와 준비에 적용하고 실행 중인 검색에는 flow로 전달한다.
대기 중인 컴파일은 FIFO로 처리하며 요청 수와 질의 UTF-8 바이트 합계 중 한도를 넘으면
RangeError로 거절한다. 두 대기 한도는 0부터 지정할 수 있다.
매처의 `free()`가 유휴 Worker를 반환한다. 대기 중 취소하면 대기열에서 제거하고 실행 중
취소하거나 해제하면 해당 Worker를 종료한다. 실패한 작업은 호출자에게 오류를 전달한다.
`await engine.free()`는 모든 대기 요청을 거절하고 Worker를 종료한다. Node.js에서는
종료 완료까지 기다리며 브라우저에서는 종료 요청까지 확인한다.
한 매처는 한 번에 한 요청을 받는다. `visitMatchesAsync(text, emit, source, flow)`는
동기 visitor의 순서와 좌표를 보존하고 배치마다 소비 완료를 기다린다.
`batchSize`와 `batchBytes`는 각각 한 배치의 건수와 개별 일치 JSON의 UTF-8 크기 합을
제한한다. 기본값은 256건과 256 KiB다. 더 큰 단일 결과는 RangeError로 종료한다.
Worker는 전송 중인 한 배치와 크기를 검사하는 현재 일치 하나를 보유할 수 있다.
원문과 검색 작업 공간, 소비자가 저장한 결과는 별도다.

반환값의 `progress`는 엔진의 열거 및 검증 상태다. `consumed`는 콜백이 처리한 수,
`stopped`는 콜백의 false 반환 여부다. 마지막 배치를 처리할 때 엔진이 이미
완료될 수 있다. 소비자 오류, 취소, `free()`는 진행 중인 요청을 거절하고 Worker를
종료한다. 이미 실행 중인 소비자 작업의 취소는 소비자가 담당한다.
브라우저는 모듈 Worker를 사용한다. 공유 메모리를 사용할 수 있으면 shared,
그 밖에는 message 전송을 선택한다. message는 수신 확인 후 다음 배치를 요청한다.
주석 범위 밖의 Literal 검색은 문서별 물리 문자열 커서와 UTF-16 변환 위치를
유지하고, 바이트 한도를 넘긴 다음 일치 하나를 다음 배치로 넘긴다.
형태와 주석 검색은 WebAssembly JSPI를 지원하는 Worker에서 문서별 방문자를
수신 확인까지 일시 중단하고 같은 실행 위치에서 재개한다. JSPI가 없는 환경의
message 전송은 배치마다 문서 앞부분을 다시 검사할 수 있다.
전체 원문·다중 원문과 발생 위치 조회를 지원하며 입력 스트림은 shared에서 사용한다.

### 다중 입력 배치

`compileAsync` 결과의 `visitBatchAsync(texts, emit, source, flow)`는 문자열 배열을 한 요청으로
전달한다. `inputCount`와 `inputBytes`로 입력 개수와 UTF-8 합계를 지정한다. 한도를 넘으면
전송 전에 RangeError로 거절한다. 각 입력은 독립적으로 검색하며 콜백은 배열 인덱스와
일치를 받는다. 출력 바이트 한도는 [인덱스, 일치] 쌍의 JSON 크기를 합산한다.
반환된 progress 배열은 검색을 시작한 입력 순서이며 소비 중단 시 앞서 검색한 입력을 포함한다.

### PostgreSQL 비동기 소비

`await postgresSearchAsync(matcher, fields, bound, options)`는 비동기 매처의
후보 조건과 `visitMatchesAsync(rows, documentLimit, emit, flow)`를 제공한다.
기본적으로 각 필드의 배치를 처리한 뒤 다음 필드와 행을 읽는다. `flow`에
`inputCount`와 `inputBytes`를 함께 주면 한 요청에 여러 행을 묶는다. 입력 개수는
선택한 열 수와 행 수의 곱이며 한 행이 두 한도 중 하나를 넘으면 RangeError가 발생한다.
남은 문서 한도까지 행을 읽고, 바이트 한도를 확인할 때 다음 한 행을 보유할 수 있다.
콜백 중단 시 선행 검색이 끝난 필드도 검증 상태에 포함한다. 반환값의 `reason`은
후보 소진 `exhausted`, 문서 한도 `document-limit`, 콜백 중단 `consumer-stop`을
구분한다. 중단한 문서는 끝까지 처리한 문서 수에 포함하지 않는다. 호출자는
같은 스냅샷에서 그 문서부터 다시 처리한다. `enumerations`와 `verification`은
검색한 필드들의 열거와 검증 상태를 각각 집합으로 누적한다.
취소와 오류는 행 반복자를 닫고 요청을 거절한다.

### 검색 정책과 조합

Rust `Engine::compile`과 JavaScript 검색 엔진의 `compile`은 `smart`, `exact`,
`broad`, `literal` 모드와 파생형, 구 간격 설정으로 `SearchMatcher`를 만든다. 기본 형태
검색은 NFC·NFD 앵커를 함께 사용한다. 현대 한글은 두 표기가 섞이거나 받침만
분리되어도 원문의 음절 전체를 기준으로 좌표를 반환한다. 단일 호출은 `Engine::search` 또는
`engine.search`에서 같은 컴파일·검색 경로를 사용한다.
기본 npm 배포물은 같은 준비 인터페이스에서 탐색 복구 `fuzzy`와 통사 정밀도 `precise`를
지원한다. Rust에서는 `fuzzy`에 `robust`, `precise`에 `robust`와 `contextual-evidence`
기능을 사용한다. 공통 검색은 선택한 입력 범위에서 물리적 좌표를 반환하고 복구한
일치를 표시한다. Smart 구와 괄호 대안에서는 각 질의 단위의 복구·정밀 검증 결과를
기존 질의 순서, 대안 및 구 간격에 따라 결합한다. 하나 이상의 복구 범위를 포함한
일치는 복구로 표시한다. Fuzzy는 Smart와 Exact에서 적용한다. Exact의 복구는 표준
형태를 검증한 뒤 투영된 원문 범위의 양끝도 독립 어절 경계인지 확인한다. Precise는
Smart·Exact·Broad의 후보에 근거가 확인된 경쟁 분석을 적용한다.
Precise는 원문에서 구를 결합할 때 독립 문장 경계를 검증한다. Rust의 `precise`와
JavaScript의 `precise: true`는 복구 여부와 관계없이 같은 검증을 사용한다.
관계가 모호하면 결과를 유지하고 구조 탐색 한도는 검증 진행 상태에 반영한다.
Literal의 고급 기능 및 Broad의 Fuzzy는 컴파일에서 옵션 오류를 반환한다.
Rust의 `Engine::prepare_fuzzy_recall`은 Fuzzy에 고유 명사와 경쟁하는 대안을 추가한다.
반환한 계획의 `compile`과 JavaScript의 `fuzzyRecall: true`는 같은 정책을 선택한다.
Node.js와 브라우저의 `createKfind()`는 검색 자료를 읽기 전에 엔진을 반환한다.
브라우저에서 검색 자료를 가져오거나 응답 본문을 읽는 중 `TypeError`가 발생하면
HTTP 캐시를 사용하지 않고 한 번 더 요청한다. 취소와 HTTP 오류는 즉시 전달한다.
비동기 `compile`과 `search`는 형태 질의에 필요한 Full POS와 보강 용언을 준비하고,
만들어진 질의 계획에 따라 compact 성분 자료와 용언 문형을 준비한다. Literal 모드는
검색 자료를 요청하지 않는다. 같은 엔진에서 진행 중인 리소스 설치를 공유하고,
오류를 호출자에게 전달한 뒤 다음 요청에서 재시도할 수 있다. 설치한 자료는
준비한 매처 사이에서 공유한다. 직접 구성한 프로필의 Precise 결과에는 선택한 통사 또는 통사·문형 정책을
`SearchProgress.precision_profile` 또는 `progress.precisionProfile`로 표시한다.

준비한 매처의 `search`는 원문 범위(`auto`, `raw`, `text`, `comments`)와
선택적 확장자 힌트 및 결과 수 제한을 받는다. 원문의 좌표와 조각을 반환하며,
결과 수가 제한에 닿으면 추가 일치를 찾기 전에 멈춘다. 결과의 `progress`는
열거 상태(`complete`, `limited`, `stopped`)와 그 시점까지의 검증 상태를 담는다.
`search_first`(`searchFirst`)는 제한을 하나로 설정한다. `visit_matches`(`visitMatches`)는
같은 정책으로 결과를 순회하며 콜백이 중단을 요청하면 `stopped`를 반환한다.
검증을 끝내지 못한 경우까지 확인된 일치 범위를 결과에 포함한다.
줄 단위 Raw의 복구 및 정밀 검증은 물리적 줄 경계에서 나뉜 영역을 순서대로 검사한다.
일치를 반환한 뒤 중단하면 후속 영역을 검증하지 않는다.

Markdown을 작은 영역으로 나누어 해석할 때 영역에 걸친 표현의 처리를 보장할 수
없으면 `SearchProgress.presentation_limited` 또는 `progress.presentationLimited`를
표시한다. Auto는 확인한 원문 및 표현 일치를 반환하고 Text는 확인한 표현 일치를
반환한다. 열거와 형태 검증 상태는 각각의 결과를 계속 나타낸다.

기본 반환에는 일치 및 atom의 물리적 범위, 불연속 조각 및 복구 여부를 담는다.
단일 명사와 분리된 조사 복구가 같은 core에서 끝이 다른 token을 만들면 둘을 순서대로
열거한다. 한 건에서 중단하면 앞의 표준 일치만 전달한다. 구는 같은 시작점에서
가장 긴 완성 범위를 선택하므로 마지막 명사의 분리된 조사까지 포함할 수 있다.
Auto는 동일한 원문 범위를 한 번 반환한다. 표준 분석을 우선하며, 복구 여부가 같으면
불연속 원문 조각이 있는 분석을 우선한다. 동률에서는 원문 검색 순서를 적용한다.
같은 atom 경계와 질의 경로의 분석 출처는 합친다. 다른 유효한 분석은 상세 결과의
대안에 담는다.

한 매처로 한 입력을 검색한 상세 결과에 Rust `match_occurrences` 또는 JavaScript
`matchOccurrences`를 적용하면 원래 배열의 대표 인덱스와 대안 인덱스를 얻는다.
같은 시작점에 연속한 결과에서 질의 경로, 각 atom의 core와 조각, 순서가 같은
분석 인덱스가 모두 일치할 때 묶는다. 출처가 없는 결과는 개별 항목으로 둔다.
표준 분석을 우선하고 복구 여부가 같으면 token이 더 긴 결과, 동률이면 먼저 나온
결과를 선택한다. 대안 인덱스는 원래 순서다. 각 인덱스에서 기존 상세 분석과 복구
편집을 그대로 조회한다. 입력 배열의 범위까지만 묶으므로 검색 한도와 방문 중단은
원래 일치에 적용된다.

Rust `visit_occurrences`와 JavaScript `visitOccurrences`, Worker의
`visitOccurrencesAsync`는 한 입력의 연속한 동일 시작점이 끝날 때 발생 위치를 전달한다.
검증 상태는 원본 검색을 따른다. 분석 수 한도 `limit`은 함께 쓸 수 없다.
호출자가 지정한 동일 시작점 분석 수 상한을 넘으면 그 묶음을 내보내기 전에 오류가 난다.
발생 위치 한도에 도달하면 `limited`를 반환한다. 다음 시작점의 첫 일치를 미리 읽을 수 있다.

`details: true`는 형태 분석 출처와 복구 근거를 요청한다. 각 복구 근거에는 질의 atom
번호, 규칙, 편집 비용, 관측한 논리 표기와 교정 표기, 원문의 편집 범위 및 적용한
검증 정책을 담는다. 확인된 통사 구성은 판정에 사용한 근거와 원문의 조각을 포함한다.
상세 설정과 관계없이 일치의 순서와 범위, atom 범위, 질의 경로, 복구 여부와 검색의
`progress`는 동일하다. Precise의 상세 결과는 각 atom의 관찰 상태와 해석을 담는다.
추가 관찰이나 근거 좌표의 투영에서 생긴 불완전성은 해당 상세 항목에 기록한다. 해석마다 통사 역할,
용언·품사, 질의 출처 지지 여부, 문형 판정 및 원문의 주어·목적어 조각을 제공한다.
Rust는 UTF-8 바이트, JavaScript는 UTF-16 코드 단위를 사용한다.

Literal 모드의 컴파일은 원문의 고정 부분 문자열을 찾는 재사용 매처를 만든다.
질의 전체를 원문의 물리적 문자열과 비교한다.

준비한 매처의 `candidate_plan`(`candidatePlan`)은 같은 원문 범위에서 일치할 수
있는 문서의 필요조건을 반환한다. Raw 형태 검색과 Literal은 활성 원문 앵커를
사용한다. Raw에서 Precise만 사용하는 경우에도 같은 앵커가 필요하다. Raw Fuzzy는
복합 질의의 Literal atom에만 원문 조건을 적용한다. 표현 투영을 사용하는 형태 검색과
필수 앵커가 없는 Fuzzy는 전체 범위 조건을 반환한다. 후보의 원문 전체를 같은 매처의
`search` 또는 `visit_matches`로 검증한다.

### 사전 프로필

Minimal은 내장 자료, Standard는 Full POS·보강 용언·성분, Full은 Standard와
술어 프레임을 사용한다. 구성은 자원 선택 범위이며 검색 옵션은 별도로 지정한다.
프로필을 지정한 배포 자원은 버전에 대응하는 SHA-256으로 확인한다.
CLI와 npm은 해당 질의가 쓰는 자원만 읽는다. Rust 생성자는 호출자가 제공한 묶음을
검증한다. 사용자 사전은 독립적으로 지정한다.

### 후보 조회 예산

전체 후보 거부는 실행 전에 최종 조건을 판정한다. 필수 앵커 길이는 UTF-8 바이트이며
AND는 가장 긴 필수 길이, OR은 분기별 보장 길이의 최솟값이다. 물리 스캔은 DB 실행
계획으로 확인한다. 후보 수에는 탈락한 행도 포함하며 바이트는 검색 필드의 UTF-8 합계다.
NULL과 빈 필드는 0바이트다. 한도와 같은 행까지 허용하고 다음 행 또는 EOF를 확인한다.
시간 예산은 행 사이에 확인한다. 블로킹 조회와 단일 원문 검증에는 드라이버 취소나
서버 제한이 별도로 필요하다. 재조회는 같은 스냅샷에서 마지막 검증 키 다음부터 시작한다.

### MySQL과 MongoDB 원문 조회

Rust의 `mysql::predicate`와 `mongodb::filter`, WASM의 `mysqlPredicate`와
`mongoFilter`는 필드마다 같은 CandidatePlan을 적용하고 OR로 결합한다.
MySQL은 utf8mb4 VARCHAR·TEXT를 이진 LIKE로 비교하고 각 물음표에 순서대로
패턴을 바인딩한다. MongoDB는 문자열과 객체 경로의 리터럴 정규식을 사용한다.
표현 한도 초과 시 전체 후보와 사유를 반환한다. 호출자는 접근 조건과 AND로
결합하고 같은 읽기 시점의 원문과 고유 키를 전달한다.

두 모듈의 Search와 JS의 `mysqlSearch`, `mongoSearch`는 PostgreSQL과 같은
문서 페이지와 일치 방문자를 제공한다. JS의 Async 변형은 같은 Worker 배치와
소비 완료 대기를 사용한다. `withMatcher` 콜백은 `compileAsync`와 같은 매처를
받으며 방문 결과는 필드별 `enumerations`와 `verification` 집합을 포함한다.
MongoDB의 누락·null은 건너뛰고 배열 요소는
인덱스를 포함한 독립 경로로 검증한다. 문서 내부에서 중단하면 직전 완료
문서의 키부터 재개해 중단한 문서를 다시 검증한다.

### PostgreSQL 원문 조회

Rust의 `postgres::predicate`와 WASM의 `SearchMatcher.postgresPredicate`는 PostgreSQL 17
UTF8의 text·varchar 열에 적용할 괄호 안 조건과 순서 있는 text 인수를 만든다.
호출자가 이미 사용한 인수 개수부터 이어 붙인다. 각 열에서 독립적으로 필요조건을
계산하고 열 사이에는 OR를 적용한다. NULL은 원문이 없는 필드다. Contains는 C
컬레이션에서 LIKE의 특수 문자를 이스케이프한 포함 패턴으로 비교한다. 표현 불가능한
앵커나 SQL 전개 예산 초과는 전체 후보로 완화하고 사유를 반환한다.

호출자는 권한과 필터가 적용된 원문 행을 안정적인 고유 순서로 같은 snapshot에서
공급한다. Rust의 `postgres::Search`와 JS의 `postgresSearch`는 계획과 동일한 매처와
범위로 각 필드의 전체 일치와 진단을 구한다. 문서 제한은 일치한 행에만 적용한다.
페이지 중단과 후보 소진을 구분하고 미일치 필드에서도 관측한 불완전 상태를 보존한다.
전송 실패나 취소는 오류로 전달한다.

`page`는 한 문서의 일치를 모아 전달한다. Rust `visit_matches`와 JS `visitMatches`는
행·필드·일치 순으로 동기 방문자에게 한 건씩 전달한다. 방문자가 false를 반환하면
현재 문서를 포함해 문서 수를 세고 페이지 전체를 멈춘다. 이때 열거 상태는 stopped,
후보 소진은 false이며 검증 상태는 방문한 범위에만 적용된다.

세 DB의 JS `visitMatches`와 동기·Worker `withPolicy`는 콜백이 Promise나
thenable을 반환하면 즉시 방문을 멈추고 정착을 기다리지 않고 TypeError를 전달한다.
`visitMatchesAsync`와 비동기 콜백을 받는 `page`는 콜백 완료를 기다린다.

### Rust 비동기 실행 예제

Tokio 예제는 공유 매처를 제한된 blocking 작업에서 실행한다. 연결과 커서는
비동기 작업이 소유한다. 요청마다 한 원문 배치만 넘기고 일치 채널이 가득 차면
동기 방문자가 기다린다. 수신 종료 시 방문자를 중단하고 트랜잭션을 롤백한다.

### Rust 엔진과 리소스

`InputSearcher::search_path`와 `search_reader`는 수집한 행과 상세 결과 전부를 반환한다.
이 결과와 `SearchMatcher::search`가 반환하는 배열은 입력 작업 공간과 별도로 커진다.
`search_reader_limit`은 일치 수가 상한을 초과하면 `CollectionError::MatchLimit`,
입력 처리에 실패하면 `CollectionError::Input`을 반환한다.
`search_path_stream`과 `search_reader_stream`은 `capture_records`가 켜져 있을 때
열린 행의 `MatchBatch`와 마지막 `Line`을 순서대로 전달한다. 각 배치의 근거 인덱스는
해당 배치 기준이다. 콜백에서 false를 반환하면 열거를 중단하며 반환된 records는 비어 있다.
콜백이 계속 보관하는 결과는 호출자가 관리한다.

Rust의 `Engine::new()`는 내장 사전 프로파일을 초기화한다. Full POS, 보강 용언,
성분 리소스를 함께 쓰려면 `Engine::with_resources(ResourceBundle)`로 구성한다.
`Engine::load_predicate_frames`는 이후에 컴파일할 Precise 질의에 문형을 설치한다.
`expert::compile_syntax_search`와 Contextual WASM의 `compileSyntaxSearch`는 같은 엔진을
공유하며 해당 질의를 통사 정책으로 컴파일한다.
리소스는 검증이 끝난 뒤 엔진에 설치하며 동일 엔진에서 컴파일한 매처가 공유한다.

```rust
use kfind::{Engine, SearchQueryOptions, SourceOptions};

let engine = Engine::new()?;
let matcher = engine.compile("v:걷다", SearchQueryOptions::default())?;
let result = matcher.search("길을 걸었다.", SourceOptions::default());
```

`Engine::search`는 원문, 질의, `SearchQueryOptions`, `SourceOptions`를 받는다.
`SearchCompileError`는 잘못된 질의, 정책 오류 및 필수 성분 리소스 누락을 전달한다.
`SearchProgress`의 정밀 프로파일은 통사만 확인했는지 문형도 사용했는지 표시한다.

성분 리소스가 필요한 계획은 준비 단계에서 해당 요구를 드러낸다. 구조 검증을
보강할 수 있는 계획은 프로파일에 포함된 성분 자료를 사용한다. Literal은 형태 사전을
요구하지 않는다. 구체적인 리소스 형식 및 검증은 [리소스 사양](resources.md)을 따른다.

성분 자료는 인코딩 크기 128 MiB 이하를 요구한다. 디코더는 설치 전에 엔진 버전,
각 섹션의 SHA-256 및 payload 구조를 검증한다. Native는 큰 섹션의 digest와 구조
검증을 병렬로 진행할 수 있으며 WASM은 순차 검증한다. Native CLI에서 배포 프로필을
명시하면 같은 버퍼의 파일 전체 해시와 내부 검증을 병렬로 계산할 수 있다.
두 검사 모두 통과해야 하며 파일 전체 해시 오류를 먼저 보고한다.

### JavaScript 엔진과 수명

`@kfind/kfind`는 `createKfind()`로 엔진을 만든다. `await engine.compile(query, options)`은
`SearchMatcher`를 반환하며 `await engine.search(text, query, options)`는 같은 계층에서
한 번 검색한다. 준비한 매처의 검색은 동기 API다. 컴파일 옵션은 `mode`, `derived`, `maxGap`, `fuzzy`, `fuzzyRecall`, `precise`다.
실행 옵션으로 `scope`, `extension`, `limit`, `details`를 지정한다.

`SearchMatcher.search`, `searchFirst`, `visitMatches`는 컴파일한 검색 정책을
적용한다. 완료된 작업의 매처와 엔진 수명은 각각 `free()`로 종료한다. Node.js와 브라우저
번들러는 동일한 형식의 리소스를 사용하며 바이트의 위치는 `@kfind/kfind/assets`에서
읽는다. 컴파일 오류에는 지원하지 않는 옵션이나 잘못된 질의, 필요 리소스 오류가 포함된다.
`engine.free()`는 준비 중인 호출을 거절하고 엔진이 시작한 리소스 읽기를 취소한다.
이미 반환된 매처는 자신의 `free()`를 호출할 때까지 사용할 수 있다.

### 명시적 관계

`RelationQuery`의 링크는 선택한 경로에서 0부터 센 앞 위치, 뒤 위치, 관계 이름으로
구성한다. 기본 Confirmed는 근거가 확인된 경로를, Possible은 미판정 경로도 반환한다.
주격과 주제 표지를 각각 subject와 topic으로 지정한다. object, modifier, genitive,
determiner, negative-auxiliary, vowel-auxiliary 및 subject는 하나의 구조에서 함께
확인할 수 있다. topic과 adverb는 단일 링크로 지정한다.

`SearchMatcher::visit_relations`는 Raw 영역에서 표준 형태 후보를 검증한다.
영역 검증 자체가 실패하면 결과를 보류한다. Possible에서는 그래프나 작업 공간
한도로 미판정인 일치를 사유와 함께 반환할 수 있다. 검증 상태도 별도로 확인한다.
JavaScript의 `relations.links`도 같은 경로 위치를 사용한다. 반환 범위는 Rust에서
UTF-8 바이트, JavaScript에서 UTF-16 코드 단위다. Fuzzy·Precise와의 결합은 오류다.

### 추출 문서 영역

GitHub Release의 선택 설치 파일 `kfind-documents-<Rust 호스트 트리플>-<버전>.tar.gz`는
워크스페이스 버전의 실행 파일과 라이선스 고지를 담는다. 같은 이름 뒤에 `.sha256`을 붙인
파일로 압축본을 검증한다. 성분 자료는 같은 릴리스의 component 자원을 사용한다.

`kfind-documents`는 문서 식별자와 읽기 순서, 구조 위치, 논리 텍스트를 영역별로 전달한다.
각 영역은 독립된 Raw 입력이다. 일치와 분석, 복구의 UTF-8 범위는 해당 영역의 텍스트 기준이다.
페이지와 텍스트 블록 또는 XML 부품과 문단·표·셀 경로로 출처를 식별한다.
PDF는 페이지의 모든 텍스트에 공통인 축별 배율과 평행 이동을 정렬 전에 적용한다.
서로 다른 변환, 회전, Form XObject가 있는 페이지에서는 블록 좌표로 순서를 추정한다.
XML 부품은 manifest 또는 관계가 요구하는 루트 요소와 대조한다.
본문과 머리말·꼬리말·각주·미주는 XML 위치의 `story`로 구분한다.
영역별 검색 진행 상태와 문서 추출 상태를 별도로 전달한다.

첫 인자 `kfind --documents`는 같은 버전의 문서 CLI에 나머지 인자를 전달한다.
위임 시 기본 출력은 경로·구조 위치와 영역 텍스트이며 `--json`으로 JSONL을 선택한다.
직접 실행 시 기본값은 JSONL이다. `--count`는 문서당 물리적 일치 수를 세고
`--limit`은 문서당 일치 열거를 제한한다. `--quiet`은 첫 일치에서 멈춘다.
검증 완료와 열거 중단을 구분한다. 파일 탐색과 사전 경로는 Native CLI와 공유한다.
Smart·Exact·Broad·Literal, 파생형, Fuzzy·Fuzzy Recall, Precise와 구문 간격은
Rust 검색 옵션을 따른다.

별도 실행 파일 `kfind-documents [--component FILE] [--fuzzy] [--type pdf|docx|hwpx] QUERY PATH...`는
문서 파일과 디렉터리를 검색한다. `--literal`은 질의 문자열을 그대로 찾는다.
반복 가능한 형식 필터는 컨테이너와 내부 구조를 확인한 결과에 적용한다.
표준 출력의 JSONL은 문서 식별자와 영역 순번, 구조 위치, 영역 내 UTF-8 범위와
각 문서의 종료 상태를 전달한다. 종료 코드는 일치 0, 일치 없음 1, 오류나 불완전 검색 2다.
일반 출력과 진단에서는 경로·영역·본문의 제어 문자를 이스케이프한다.
사전 TSV 헤더 오류는 원본 위치와 필요한 열 이름으로 안내한다.

`--extract PATH`는 한 파일의 Document JSON을 출력한다. JavaScript의
`engine.visitDocument(document, matcher, emit)`은 동기 매처에 각 영역을 전달하고
영역 순서대로 진행 상태를 반환한다. 일치 범위는 영역 내부의 UTF-16 코드 단위다.

`--isolate`는 문서별로 추출 자식을 실행한다. `--timeout-ms` 또는
`--max-extract-bytes`를 지정하면 격리를 적용한다. 부모는 파서 기한 초과나
추출 응답 한도 초과 시 자식을 종료하고 회수한다. 해당 문서는 미완료다.
이 한도는 자식과 부모의 전체 메모리를 제한하지 않는다.

### 원문 매핑과 정밀 검증

Text와 Comments의 논리 문자열은 원문의 연속 또는 불연속 구간에 대응한다.
보존된 조각은 내부 상대 오프셋을, 엔티티나 구분자처럼 치환한 조각은 치환된 범위 전체를
가리킨다. 상세 요청은 원문에 매핑한 복구 편집과 통사 구성, 문형 판정에 사용된 논항 조각을
반환한다.

관형형 출처만 있는 후보는 뒤쪽 머리를 요구한다. 원문 끝까지 확인한 서술어 구성,
직접 꾸미는 명사구 또는 격 논항과 같은 형태·통사 제약이 대상 경로를 배제할 때만
해당 후보를 제외한다. 미래 관형형은 같은 조건에서 어휘 부사와도 비교한다.
유효한 대안이 있거나 구조를 확인할 수 없으면 원문 일치 범위를 보존한다.

관형형의 문장 전체가 분석 창을 넘을 때는 문장 시작부터 완전한 어절까지의
분석으로 남은 문맥이 판정에 영향을 주지 않음을 확인할 수 있다. 목적격 논항과
경쟁 성분이 미확정이면 검증 한도를 유지한다. 상세 해석은 관측한 범위를 따른다.

각 해석은 질의 출처와 실제 원문을 연결하고 문형 지지를 기록한다. 예를 들어
목적격 문형 경쟁은 관측한 목적어와 경쟁 용언의 사전 문형을 대조한다. 문형 표기와 명사구
구성이 모두 가능한 `-기로`는 절 표지에 부분 지지를 기록한다. 보조 용언의 원문 어간과
질의 출처가 일치하면 보조 용언의 표제어와 품사를 제공한다.

### 분석 조사용 바인딩

Rust의 일반 검색 경로는 `Engine::compile`, `SearchQueryOptions`, `SearchMatcher`와
투영된 결과·진행 상태를 사용한다. 선택 기능은 같은 옵션 구조체를 사용한다.
고유 명사 대안 복구는 `Engine::prepare_fuzzy_recall`로 준비한다. 복구 근거의 `rule`과
`supporting_rules`는 문자열이며 소비자는 새 식별자도 원문 그대로 전달할 수 있다.

`robust`로 노출되는 `expert::RobustnessPolicy`와 `expert::RecoveryRule`은
실험적 복구 엔진의 분기를 나타낸다. 새 정책과 규칙에 따라 열거형이 확장되므로
모든 변형을 열거한 match는 업데이트 때 수정이 필요할 수 있다.
개별 규칙을 분류할 때는 `RecoveryRule::id()`로 식별하고 나머지 ID를 보존한다.

`kfind::expert`와 `@kfind/kfind/expert`는 사전 구성, 후보 계획 조회와 개별 분석
판정의 조사 경로다. 리소스는 호출자가 제공하며, 원문 후보 조회 계약은
[외부 인덱스 조회](../docs/retrieval.md)를 따른다.

### SQLite 스칼라 함수

`kfind-sqlite`의 `register_functions`는 호출자의 SQLite 연결에 고정된
`ResourceBundle`과 `CompileOptions`로 `kfind_match(body, query)`와
`kfind_matches(body, query)`를 등록한다. 두 인자는 UTF-8 TEXT를 받으며 어느 한쪽이
NULL이면 결과도 NULL이다. 빈 원문은 빈 검색 결과를 반환하며 빈 질의는 컴파일 오류다.

`kfind_match`는 일치가 있으면 1, 없으면 0을 반환하며 판정에 사용한 검색에서 구조 검증
불완전을 관측하면 SQL 오류를 반환한다. `kfind_matches`는 모든 일치의 원문 byte span,
atom span, route, provenance와 `structuralVerificationIncomplete` 플래그를 JSON으로
반환한다. 호출자가 일치 결과와 함께 구조 진단을 수집할 때는 `kfind_matches`를 사용한다.
각 일치를 순서대로 직렬화하며 SQL 반환값은 전체 JSON 문자열을 담을 공간이 필요하다.
리소스 초기화와 컴파일 오류는 호출자에게 전달한다.
두 함수는 직접 실행한 SQL에서 사용한다. 스키마에 저장되는 표현에는 리소스와 설정의
수명이 연결되어 있지 않으므로 SQLite의 `DIRECTONLY` 조건을 적용한다.

### SQLite 참조 인덱스

`search_with_budget`은 검색 전 전체 후보 허용 여부를 확인하고 후보 수, UTF-8
바이트와 단조 경과 시간을 누적한다. 검증 완료 ID까지 확정하고 같은 읽기
트랜잭션에서 예산을 추가해 재개한다. `verify_rows_with_budget`의 SQL 실행과
스냅샷 유지는 호출자가 담당한다. 행 요청 직전과 직후에 시간 예산을 검사한다.
빈 결과와 NULL에도 만료를 적용하며 NULL은 후보 수와 재개 키를 바꾸지 않는다.
실행 중인 SQL을 중단하려면 호출자가 SQLite의 취소 수단을 사용한다.

`IndexedStore`는 SQLite main schema에서 별도의 원문 테이블과 인코딩 Unicode scalar
1–3 gram FTS5 인덱스를 관리한다. 원문 변경과 인덱스 변경은 같은 SQL 문과
transaction에서 적용되며 rollback도 함께 적용된다. 인덱스 포맷은 사전·형태 규칙
버전과 독립적이다. 원문과 인덱스의 일관성 검사는 `check_integrity`, 재구축은
`rebuild`로 실행한다. Backfill은 transaction에서 원문을 삽입한다.
두 인덱스의 `open`은 생성 시 정의한 테이블, FTS5 설정, view와 세 trigger의
SQL 토큰을 검사한다. 공백, 주석과 따옴표 밖의 ASCII 대소문자는 구분하지 않는다.
외부 마이그레이션 후에는 다시 열어야 한다. 정의가 바뀌면 원래 생성 정의를 복원하고
쓰기 연결에서 `check_integrity`로 누락을 검사한다. 불일치가 있으면 `rebuild` 후 다시 검사한다.

검색은 문서 ID 순서로 원문 전체를 검증한다. 호출자는 `SearchMode::Indexed`와
`SearchMode::Scan`을 선택할 수 있다. 인덱스 계획이 전체 후보로 완화되면 직접
스캔을 사용한다. `SearchOptions`로 문서 ID cursor와 문서당 일치 수 상한을 전달할 수
있다. 같은 snapshot의 여러 페이지에는 읽기 transaction 하나를 사용한다. 상한 초과와
SQLite 중단은 오류로 전달한다. 검색 결과에는 실제 검증에서 관측한 구조 검증 불완전
여부와 호출자의 조기 종료 여부가 포함된다.

### SQLite 기존 테이블 인덱스

검색창은 권한 범위의 원문을 대상으로 후보를 확인한 뒤 형태 검증을 수행하고 결과 수를
제한한다. Cursor는 정렬 키를 포함하며 같은 원문 snapshot, 검색어와 권한 범위에서
사용한다. 구조 검증 불완전은 읽은 원문에서 관측한 진단이며 소진, 페이지 경계 및
사용자 취소는 별도의 실행 상태다.

`SourceIndex`는 호출자가 소유한 main schema의 rowid 테이블을 대상으로 한다.
인덱스마다 이름, 단일 `INTEGER PRIMARY KEY` 열과 단일 TEXT 열을 지정한다.
원문은 원래 테이블에서 읽으며 NULL 열은 검색 범위에서 제외한다. 복수 field는
각각 인덱싱하고 검증한다.

설치와 backfill은 쓰기 transaction 하나에서 이루어진다. 연결별 쓰기 초기화는
`register_source_index_writer`를 사용한다. SQLite가 REPLACE의 암시적 삭제에도
삭제 trigger를 실행하도록 쓰기 연결의 `recursive_triggers`가 켜져 있어야 한다.
`open`은 포맷과 schema를 확인하며 `drop_index`는 인덱스가 만든 객체만 제거한다.

`candidate_ids`는 ID를 반환하는 subquery와 바인딩을 제공한다. 전체로 완화된
계획은 범위 SQL을 그대로 사용한다. 호출자는 tenant, 권한, 상태 등의 조건을 SQL에
적용하고, 그 SQL이 돌려준 ID와 전체 원문만 `verify_rows`에 전달한다.
결과 수 제한은 형태 검증 이후에 적용한다. 조회와 검증에 동일한 snapshot을 사용한다.

SQLite planner는 gram 집합을 단순한 FTS Boolean 조건으로 표현할 수 있을 때
한 번의 MATCH로 실행한다. 깊게 중첩된 계획은 같은 단계의 gram 대안을
하나의 MATCH로 묶고 상위 조건을 CTE 집합 연산으로 공유하며
바인딩과 SQL 한도에 맞춰 조건을 완화할 수 있다.
