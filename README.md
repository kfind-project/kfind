kfind는 한국어 단어의 활용형을 원문에서 찾습니다. 미리 형태소 색인을 만들지 않고 파일과 문자열을 검색할 수 있습니다.

Node.js 환경에서 npm CLI를 설치하고 두 문장에서 ‘걷다’를 찾아보세요.

```sh
npm install --global @kfind/kfind
printf '%s\n' '길을 걸었다.' '매일 걷고 있다.' | kfind 걷다
```

```text
<stdin>:1:4:걸었다
<stdin>:2:4:걷고
```

네이티브 CLI에서 `printf '걸으셨다\n' | kfind --json --morphology v:걷다`를 실행하면
각 분석의 `origins[].morphology`에서 ㄷ 교체와 선어말 어미 `-시-`, `-었-`을 확인할 수 있습니다.
두 어미의 `coordinates.prefinals`는 같은 음절 ‘셨’을 가리킵니다. [형태 근거와 좌표](specs/bindings.md)에서 합성 관계와 후행 용언의 활용도 확인할 수 있습니다.

자동 단어 검색은 사전에서 용언과의 결합을 확인한 부사 어기도 찾습니다.
`그릇`은 ‘그릇을 씻었다’와 ‘그릇된 판단’에, `무던`은 ‘무던한 사람’에 일치합니다.
`다`는 ‘최선을 다했다’에서 부사 어기를 찾고 ‘먹었다’의 종결 어미는 건너뜁니다.

자동 검색과 `v:`, `adj:`는 본용언의 활용형을 찾습니다. ‘읽어야 한다’의 ‘한다’처럼
보조 용언으로 쓰여도 본동사와 활용형이 같으면 `하다`와 `v:하다`에 일치합니다.
`aux:말다`는 ‘하지 마라’의 ‘마라’를, `aux:싶다`는 ‘먹고 싶었다’의 ‘싶었다’를 찾습니다.
단일 질의 `aux:`는 보조 용언의 활용 후보를 찾습니다. 성분 사전이 있으면
관형형에 붙여 쓴 보조 용언도 찾습니다. ‘아는척했다’에서 `알다`는 ‘아는’을, `aux:척하다`는
‘척했다’를 찾습니다. 사전에 보조 용언만 있으면
자동 검색은 입력한 표기만 찾습니다. 예를 들어 `싶다`는 ‘먹고 싶다’의 ‘싶다’를 찾고
‘싶었다’는 `lit:싶었다`로 찾을 수 있습니다. 문맥상 여러 해석이 가능하면
`v:걷다`로 ‘돈을 걸었다’의 ‘걸었다’도 찾을 수 있습니다. JSON의
`alternate_analyses`에서 같은 위치에 반환된 대안 분석을 확인할 수 있습니다.

‘있었다’, ‘있었고’, ‘있었지만’을 함께 찾으려면 기본형 `있다`를 검색합니다.
자동 질의 `있었다`는 입력한 표기를 찾습니다. 문자열만 남은 질의는 Precise에서 거절됩니다.

[플레이그라운드](https://kfind.pages.dev/playground)에서 직접 검색할 수 있습니다.

Python에서 여러 문자열에 같은 질의를 실행하려면 [로컬 wheel](packages/python/README.md)의
`Engine.compile`을 사용합니다. 파일 검색은 `python -m kfind --json`으로 실행합니다.
C와 C++에서는 [C SDK](crates/kfind-capi/README.md)의 공유 라이브러리를 연결합니다.

- [파일과 디렉터리 검색](#기본-검색)
- [Rust](https://kfind.pages.dev/reference/rust)와 [JavaScript](https://kfind.pages.dev/reference/javascript) 문자열 검색
- [데이터베이스 후보 검증](docs/retrieval.md)
- [PDF·DOCX·HWPX 추출](crates/kfind-documents/README.md)

[검색 정책](specs/kfind.md) · [품질과 성능 측정](docs/benchmarks/README.md)

Native와 npm CLI는 파일과 표준 입력의 첫 구간에서 헤더와 제어 문자를 확인해
바이너리를 건너뜁니다. 디렉터리에서는 조용히 제외하고 직접 지정한 파일과 표준 입력은
경로를 알립니다. 모든 입력이 제외되면 종료 코드는 1입니다.
자세한 기준은 [입력 처리 사양](specs/cli.md#13-인코딩과-바이너리-정책)에 있습니다.
PDF·DOCX·HWPX는 GitHub Release에서 선택 설치하는 [문서 검색 CLI](crates/kfind-documents/README.md)로
텍스트 영역과 문서 구조 위치를 검색합니다.

## 제품 범위

일반 구문 검색은 지정한 순서와 간격을 적용합니다. 주격 관계가 확인된 결과는
`kfind --relation 0:1:subject 'n:평가 v:마감되다' .`로 찾습니다.
문서는 `kfind --documents --relation 0:1:subject 'n:평가 v:마감되다' ./reports`로 검색합니다.
관계와 미판정 처리 기준은 [검색 API 사양](specs/bindings.md#명시적-관계)에 있습니다.

kfind는 코드와 문서에서 한국어 형태 후보를 수집하는 query-directed text
matcher입니다. 형태 분석은 검색 계획과 일치 후보 검증에 사용하며, 결과에는 원문
span과 생성 근거를 보존합니다.

지원 범위는 다음과 같습니다.

- 명사·대명사·수사와 조사 결합
- 동사·형용사의 어미, 선어말어미와 불규칙 활용
- 지정사, 보조 용언과 제한된 복합 구조
- 등록된 생산적 파생형
- 품사 태그와 최대 간격을 갖는 순서형 구 검색
- `smart`, `token`, `any` 경계 정책
- 파일 ignore 규칙, glob, 파일 유형, stdin과 명시적 입력 인코딩
- Markdown, 문단과 소스 코드 주석의 논리적 검색 및 원문 범위 투영
- 일반 text, 문맥, 집계, JSON Lines와 provenance 출력

일치 판정은 질의 표제어의 형태와 원문에서 확인한 문법 구조에 근거합니다.
한 표면형에서 문법적으로 성립하는 분석이 여럿이면 모두 검색 후보에 포함합니다.
`v:검증하다`로 `검증했다`처럼 결합된 용언을 찾고, `검증을 수행했다`처럼
명사와 용언이 분리된 표현도 찾으려면 `n:검증`을 별도로 검색합니다.

## 설치

파일·저장소 검색에는 네이티브 CLI를 사용합니다. npm 패키지는 JavaScript API와
Node.js에서 WASM 엔진을 실행하는 경량 CLI를 제공합니다.

| 항목      | 네이티브 CLI                 | npm 경량 CLI                     |
| --------- | ---------------------------- | -------------------------------- |
| 파일 탐색 | ignore 규칙, glob, 파일 유형 | 정해진 디렉터리 제외, Unicode·CP949 입력 |
| 검색 사전 | full POS 사용 가능           | 패키지의 Full POS와 보강 자료    |
| 입력 처리 | 파일·stdin 점진 검색 | 파일·stdin 점진 검색, 미확정 구간 임시 저장 |
| 일반 출력 | 일치한 줄, 선택적 문맥       | 일치한 부분 문자열               |
| JSON      | 줄·이벤트 단위               | 개별 일치 단위                   |
| offset    | byte                         | UTF-16 code unit                 |

설치 방식을 바꾸면 검색 대상과 출력 소비 코드도 점검해야 합니다.
[설치와 호환성](https://kfind.pages.dev/guide/installation)에 상세 범위를 설명합니다.

macOS와 Linux에서는 Homebrew로 CLI와 같은 버전의 형태 리소스를 설치합니다.

```sh
brew install seokminhong/brew/kfind
kfind --check-data
```

Rust 1.97 이상에서는 현재 source를 설치할 수 있습니다.

```sh
cargo install --locked --path crates/kfind-cli
```

JavaScript와 TypeScript에서는 `npm install @kfind/kfind`로 설치합니다.
느린 출력 스트림에 연결할 때는 [비동기 매처](packages/kfind/README.md#비동기-결과-처리)의
`visitMatchesAsync`로 배치 크기를 제한하고 각 콜백의 완료를 기다릴 수 있습니다.
소스에서 직접 빌드하려면 저장소에서 WASM과 npm
배포물을 빌드합니다. 생성한 tarball을 사용할 프로젝트에 설치합니다.

```sh
pack_dir="$(mktemp -d)"
npm pack ./packages/kfind --pack-destination "$pack_dir"
cd /path/to/project
npm install "$pack_dir"/kfind-kfind-*.tgz
```

`createKfind()`는 재사용할 검색 엔진을 만듭니다. 비동기 `compile`은 질의와
필요한 자료를 준비합니다. 같은 질의의 매처는 여러 원문을 동기로 검색합니다.

```js
import { createKfind } from "@kfind/kfind";

const engine = await createKfind();
const matcher = await engine.compile("걷다");
try {
  const text = "길을 걸어 갔다.";
  for (const match of matcher.search(text).matches) {
    console.log(text.slice(match.start, match.end));
  }
} finally {
  matcher.free();
  engine.free();
}
```

npm 경량 CLI는 설치한 패키지의 명령으로 실행합니다.

```sh
npm exec -- kfind 걷다 README.md
```

npm CLI는 검증이 끝난 일치부터 출력합니다. 이후 입력 오류가 발생하면 앞선 결과를
유지하고 다른 파일을 검색한 뒤 코드 2로 종료합니다. JSON Lines를 처리할 때도
[종료 상태와 진단](https://kfind.pages.dev/cli/input-output#npm-cli)을 확인합니다.

npm의 원문 좌표는 UTF-16 코드 단위입니다. 직접 리소스를 구성하는 바인딩은
`@kfind/kfind/expert`에서 제공합니다.
`@kfind/kfind/assets`의 `componentResourceFileUrl`은 Vite 같은 browser
bundler에서 content hash가 붙은 same-origin 정적 asset URL로 변환되고, Node.js에서는
설치 package의 `file:` URL이 됩니다. SPA와 Node.js 서버 모두 같은 package 버전의
component asset을 직접 서빙할 수 있습니다. MIME, cache, CORS와 버전 교체 절차는
[resource 참조](https://kfind.pages.dev/reference/resources#npm-assets)에 정리되어 있습니다.

## 대용량 입력과 결과 처리

Rust의 `kfind-search`에서 `InputSearcher::search_reader_stream`으로 레코드를 하나씩 처리하거나
`search_reader_limit`으로 수집할 일치 수를 제한할 수 있습니다. 상한을 넘으면
`CollectionError::MatchLimit`을 반환합니다. 직접 입력을 나눠 전달하는 호스트는
[검색 세션](https://kfind.pages.dev/reference/rust#streaming)의 입력 창과 Markdown 참조 재생 절차를 따릅니다.
입력 창과 별도로 최종 결과를 보관할 메모리와 재생용 저장 공간이 필요합니다.

## 데이터베이스와 외부 인덱스

Rust와 JavaScript의 `SearchMatcher`는 검색 범위에 맞는 원문 인덱스 후보 계획을
제공합니다. 인덱스는 원문 문자열을 저장하고, 최종 일치·span·provenance는 같은
매처로 후보 원문을 검증해 얻습니다.
SQLite에서는 기존 연결의 SQL 함수로 직접 검색하거나 1–3 gram 참조 인덱스로
후보를 좁힐 수 있습니다.
PostgreSQL에서는 기존 테이블과 권한 필터에 바인딩한 후보 조건을 결합하고,
정렬된 원문을 검증해 문서 단위로 페이지를 반환합니다.

- [외부 인덱스 조회 계약](docs/retrieval.md)
- [SQLite 사용 가이드](docs/sqlite.md)
- [PostgreSQL 사용 가이드](docs/postgres.md)
- [MySQL](docs/mysql.md) · [MongoDB](docs/mongodb.md)

## 기본 검색

```sh
# 자동 품사와 smart 경계
kfind 걷다 src docs

# 독립 어절과 파생 표제어
kfind --exact 검증하다 src
kfind --derived 검증 src

# 명시적 품사
kfind n:사용자 src

# 여러 단어 중 하나 검색
kfind '걷다 | 사용자 | 검증하다' src

# 순서형 구 검색
kfind 'n:권한 v:검증하다' src --max-gap 24

# 형태 확장 없는 문자열 검색
kfind --literal '걸어' data.txt

# 기계 판독용 출력
kfind --json v:걷다 src docs
```

경로를 생략하면 pipe로 받은 stdin을 검색합니다. stdin이 대화형 터미널이면 현재
디렉터리를 검색합니다. `-`는 stdin을 명시합니다.

일반 text 결과가 화면을 넘으면 POSIX TTY와 Windows Terminal의 PowerShell에서 내장
TUI를 사용합니다. 화살표 또는 `j`/`k`로 이동하고 `q` 또는 `Esc`로 종료합니다.
`--no-pager`는 결과를 stdout stream으로 직접 출력합니다.
검색 결과가 0건이면 `--explain no-match`는 현재 질의와 옵션을 바탕으로
경계·품사·사전 설정을 확인할 재검색 옵션을 stderr에 제안합니다.

## 검색 질의

`--text`는 Markdown 표현을 해석하고, `--comments`는 주석 안에서 같은 표현을 해석합니다.
네이티브 Auto와 Text는 표시 텍스트와 줄 경계가 원문과 같은 평문 배치를 직접 검색합니다.
Markdown 표현을 해석한 결과는 원문의 바이트 범위와 조각으로 반환합니다.
기본 검색과 `--raw`는 코드, 링크 목적지를 포함한 전체 원문을 검색합니다.
형태 질의는 현대 한글을 NFC와 NFD로 섞어 쓰거나 받침만 분리한 원문도 검색합니다.

```sh
kfind --text 'v:검증하다' README.md
kfind --comments --max-gap 1 '입력을 검증하다' src
kfind --fuzzy '안내소' docs
kfind --precise '살다' docs
```

`--comments`는 파일 확장자를 주석 구분자 선택에 사용합니다. `--literal`과 함께
사용하면 주석의 마크업과 기호도 문자 그대로 찾습니다. [검색 범위와 예시](https://kfind.pages.dev/reference/cli#input-formats)

atom은 공백으로 구분합니다. 따옴표 안의 문자열은 하나의 literal atom이며,
백슬래시는 다음 문자를 escape합니다. 따옴표와 escape 밖의 `|`는 양쪽 구 중
하나를 찾습니다. 공백은 선택 사항이지만 shell의 pipe 해석을 막기 위해 전체
query를 따옴표로 묶습니다.

```sh
kfind 'v:걷다 | n:사용자 | n:검증' src
```

`|`는 구 전체를 선택할 수 있습니다. 예를 들어 `'(n:사과 | n:배) 가격'`은 두 선택지를 뒤의 atom과 결합합니다. 괄호는 중첩할 수 있으며, 완성 경로는 최대 32개입니다. `--max-gap`은 이어지는 atom 사이에 적용됩니다. Literal `|`, `(`, `)`는 escape하거나 인용합니다.

| 태그    | 품사    |
| ------- | ------- |
| `n:`    | 명사    |
| `pro:`  | 대명사  |
| `num:`  | 수사    |
| `v:`    | 본동사 활용형 |
| `adj:`  | 형용사  |
| `det:`  | 관형사  |
| `adv:`  | 부사    |
| `j:`    | 조사    |
| `intj:` | 감탄사  |
| `lit:`  | literal |

구 atom은 같은 줄에서 순서대로 나타나야 합니다. `--max-gap`은 앞 token 끝과
다음 token 시작 사이에 허용할 Unicode scalar 수이며 기본값은 24입니다. 이
옵션은 구 질의에 적용됩니다.

## 형태 확장

기본 형태 검색은 조사 결합과 활용형을 포함합니다. `--derived`를 지정하면
파생 표제어도 찾습니다.

`--literal`은 질의 인수 전체를 원문 부분 문자열로 찾습니다. 공백과 기호를 그대로
비교하므로 `kfind --literal '**사용자**' docs`로 Markdown 구분자도 찾을 수 있습니다.

## 경계 정책

| 검색 | 형태 범위 |
| --- | --- |
| 기본 | 조사·어미와 어절 내부의 형태 근거를 확인합니다. |
| `--exact` | 독립 어절에서 활용형과 조사 결합을 찾습니다. |
| `--broad` | 어절 내부의 형태 후보도 찾습니다. |

의미 모호성은 유지합니다. 문법 구조로 구분 가능한 후보는 `smart`의 component
판정으로 제한하지만, 구조도 모호하면 지원 가능한 분석을 함께 반환합니다.

## 문맥 정밀 검색

`--precise`는 후보 주변의 통사 구조를 검증합니다. 네이티브 CLI는 설치된 용언 문형
리소스도 사용합니다. 복합 질의는 각 질의 단위의 검증 결과를 결합합니다.
허용 간격 안에서도 독립 문장의 경계를 확인하면 그 경계를 넘는 연결을 제외합니다.
관형절의 논항이나 생략된 성분이 모호하면 일치를 유지합니다.

## 입력 복구

`--fuzzy`는 일부 띄어쓰기, 활용 표기와 한글 키 입력 오류를 복구합니다.
ㄹ 받침 격식체, ㅂ 불규칙 과거형과 접속 부사의 모음 혼동도 확인합니다.
`kfind --fuzzy v:만들다`는 `만둘습니다`를, `kfind --fuzzy n:비빔밥`은 `빔밥도`를 찾습니다.
분리된 조사가 확인되면 `영화 를 봤다`에서 `영화`와 `영화 를`을 함께 반환합니다.
두 범위는 JSON에서 별도 span이며 일반 출력과 `--count`는 일치한 줄을 한 번 셉니다.
구 검색은 같은 시작점에서 가장 긴 일치를 선택합니다. 예를 들어 `액션 애니메이션`은
`액션 애니메이션 보다도`에서 분리된 조사까지 포함한 한 건을 반환합니다.
지정사 어미가 반복된 `라벨이다다`에서는 `n:라벨`로 체언 범위를 찾습니다.

`--fuzzy-recall`은 고유 명사로도 쓰이는 오타를 더 찾습니다. 예를 들어
`n:신발`로 `신팔을 신었다`와 `신팔을 만났다`의 `신팔을`이 모두 일치합니다.
고유 명사와 일반 명사에 같은 조사가 붙고 두벌식 인접 키나 예사소리·거센소리 초성이
바뀌면 정상 이름도 검색될 수 있습니다.
`--json`의 `supporting_rules`에서 대안의 근거를 확인할 수 있습니다.
두벌식 키 하나의 오류로 음절 경계가 바뀐 `아낸소`도 `n:안내소`로 찾을 수 있습니다.
`안내소데서`에는 조사까지 포함한 어절 범위와 편집 위치를 반환합니다.
연속 키가 중복된 `집어넣음으면`은 `v:집어넣다`로 어절 전체를 찾을 수 있습니다.

```sh
printf '%s\n' '답이 아니다면 고칩니다.' |
  kfind --fuzzy --precise --json 'adj:아니다'
```

복구와 정밀 검색을 함께 사용할 수 있으며 결과는 실제 원문의 범위를 가리킵니다.
[복구 검색 사양](specs/matching.md#비표준-입력-복구)

## 에이전트 자동화

경로를 좁히고 각 형태 atom에 품사를 지정해 `--json`으로 검색합니다. 기본 Smart는
조사·어미와 어절 내부의 성분을 확인합니다. 설치된 full POS 사전을 자동으로 사용합니다.
`v:받아쓰다`는 `받아썼다`를 찾습니다. 합성 동사의 구성 관계와 활용이 확인되면
`v:집다`로 `집어넣고`와 `집어넣었다`를 모두 찾을 수 있습니다.

```sh
kfind --json 'n:사용자 v:검증하다' src
kfind --exact --json v:걷다 src docs
kfind --broad --json v:걷다 src docs
```

독립 어절의 활용형만 필요하면 `--exact`를 사용합니다. 어절 내부의 부분 일치까지
직접 검토할 때는 `--broad`로 후보를 수집합니다. 예를 들어 `pro:저`로 `먼저` 안의
`저`까지 찾을 수 있습니다. 수정 전에는 일치 범위 주변의 원문을 확인합니다.

프로젝트에 코딩 에이전트용 skill과 project hook을 설치하려면 다음 명령을
사용합니다.

```sh
kfind --init
kfind --init --agent codex --agent claude-code
printf 'codex\ngemini\n' | kfind --init
```

Codex는 `.agents/skills/kfind/SKILL.md`, Claude Code는
`.claude/skills/kfind/SKILL.md`, Gemini CLI는
`.gemini/skills/kfind/SKILL.md`를 사용합니다. Hook 설정은 각각
`.codex/hooks.json`, `.claude/settings.json`, `.gemini/settings.json`에 병합합니다.
설치는 기존 설정과 다른 hook을 보존하며, kfind 관리 표식이 있는 skill에 한해
기존 파일을 갱신합니다. CLI를 업데이트한 뒤 같은 대상으로 `--init`을 다시 실행하세요.
오류 메시지와 식별자는 고정 문자열, 표제어는 Smart, 명시적인 문법 관계는
Confirmed로 시작합니다. 관계 근거가 부족한 후보까지 조사할 때 Possible을 선택합니다.
일반 텍스트와 문서가 섞여 있으면 두 검색을 따로 실행하고 각 종료 상태를 확인합니다.
출력별 좌표와 부분 결과 처리는 [설치 지침](skills/kfind/SKILL.md)을 참고하세요.
`SessionStart` hook은 한국어 표제어·활용형 검색에 kfind를 사용하라는 지침을 세션
context에 추가합니다. Skill이 자동으로 선택되지 않아도 적용됩니다.

다른 도구에 전달할 skill 원문은 `kfind --init --agent custom`으로 표준 출력에서
받습니다. 프로젝트에 설치한 통합은 같은 대상 선택 방식으로 제거합니다.

```sh
kfind --uninstall --agent codex --agent claude-code
printf 'codex\ngemini\n' | kfind --uninstall
```

`--uninstall`은 kfind 관리 skill과 `kfind --agent-hook` handler만 제거합니다.
이미 제거된 대상은 제거가 완료된 상태로 처리합니다.

실행 전 hook은 shell tool이 명시적인 한글 검색 pattern으로 `rg`, `grep` 계열이나
`git grep`을 정규식 모드로 실행하려 하면 차단하고 kfind 사용을 안내합니다.
정확한 표기 검색의 `-F`, `--fixed-strings`와 `fgrep`은 허용합니다. 한글 경로,
glob, pattern file도 허용합니다. Project hook은 각 에이전트에서 신뢰한 뒤
동작하며, Codex에서는 `/hooks`로 검토하고 신뢰합니다.

## 데이터 리소스

CLI는 `--data-dir`, 설치 경로와 개발 경로에서 full POS lexicon, enriched 용언
metadata와 component resource를 찾습니다. component 파일은 실행 파일과 같은 릴리즈
버전, schema와 source digest를 가져야 합니다. `kfind --check-data`는 검색 없이 이
계약을 검증합니다.

사용자 사전은 `--user-lexicon`, `KFIND_USER_LEXICON`,
`$XDG_CONFIG_HOME/kfind/lexicon.toml`, `$HOME/.config/kfind/lexicon.toml` 순서로
탐색합니다.

```toml
[[predicate]]
lemma = "플러그인하다"
pos = "verb"
alternation = "Ha"

[[nominal]]
surface = "LLM"
```

## 개발 검증

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
python3 tools/readme-guard/check_readmes.py
```

형태 품질·성능 벤치마크의 실행과 보고 계약은
[`docs/benchmarks/README.md`](docs/benchmarks/README.md)에 있습니다.
[종합 실행기](tools/morph-compare/workflows/README.md)는 외부 분석기, 검색 모드,
인덱스와 반복 질의의 비용 및 UTF-8 원문 범위를 같은 입력에서 기록합니다.
[언어별 결과 대조](tools/release/parity/README.md)는 Rust와 npm, Python 및 C ABI의
일치 범위와 분석 출처, 검색 완료 상태를 UTF-8 원문 기준으로 비교합니다.

## 라이선스

독립적으로 작성한 소스 코드는 MIT License입니다. 국립국어원 사전에서 가공한
데이터는 CC BY-SA 2.0 대한민국 라이선스, mecab-ko-dic 유래 데이터는
Apache-2.0을 적용합니다. 적용 범위와 고지는 [`LICENSES.md`](LICENSES.md)에
있습니다.

네이티브 CLI에서 구조 context의 window·graph·좌표 판정에 실패한 후보가 있으면
`structural_verification_incomplete` 진단을 stderr에 표시하고 종료 코드 2를 반환합니다.
이미 찾은 결과는 유지하지만 불완전한 결과로 처리해야 합니다.
