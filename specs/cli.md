# 사용법과 CLI 계약

이 문서는 [kfind 기술 사양서](kfind.md)의 현행 규범적 계약이다.

### 배포 사전 선택

`--resource-profile minimal`은 내장 자료로 검색한다. 성분이 필요한 질의에는
`standard` 또는 `full`을 쓴다. Standard의 전체 품사·보강 용언·성분과 Full의 추가
술어 프레임은 질의가 사용할 때 읽는다. `--data-dir`로 설치 위치를 지정하고
`--check-data`와 프로필을 함께 주면 전체 구성의 해시를 검사해 경로와 버전을
JSON으로 출력한다. 사용자 사전은 별도다. 문서 프로그램은 자체 자원 옵션을 쓴다.

## 0. 제품 계약

이 절은 뒤의 일반 설명보다 우선한다.

### 0.3 CLI 세부 정책

- 첫 인자 `--documents`는 같은 버전의 선택 설치 CLI에 위임한다.
  `--relation 0:1:subject`는 UTF-8 원문을 물리 행별로 검증한다. `--json` 등 공통
  옵션과 순서를 바꿀 수 있다.
  BOM과 줄바꿈을 제외하고 4 MiB를 넘긴 행은 건너뛰고 경로, 행 번호와 사유를
  보고한다. 이후 행의 검색을 계속하며 부분 결과의 종료 코드는 2다. 관계 옵션을 반복해
  복수 링크를 요청하고 `--relation-policy possible`로 미판정을 포함한다.
  JSONL의 line은 1부터, span은 행 시작부터 UTF-8 바이트로 센다. 문서 관계는
  `--documents --relation`으로 요청하며 [영역 좌표](bindings.md#추출-문서-영역)를 쓴다.
  일반 관계 검색은 Raw 행을 사용한다. JSONL 일치에는 `coordinates: "line-utf8"`,
  `span`, `queryAtomIndices`, `relationConfirmed`와 `relationUncertainty`를 담는다.
  미판정은 Possible에서만 반환하고 위반은 두 정책 모두 제외한다. 검증 한도에
  도달하면 Confirmed는 해당 행의 일치를 보류한다. Possible은 한도에 따른
  미판정 일치도 반환할 수 있다. `type: "verification"`에 verification과 enumeration을
  기록한다. 이때 전체 종료 코드는 2다.

- 기본 검색은 디코딩된 원문 전체의 일치에 문서·주석의 표현 형식을 걷어낸 일치를
  합친다. 같은 원문 범위는 한 번 반환한다. `--raw`는 원문을 그대로 읽는다.
  줄 경계를 넘지 않는 원문 질의는 필요한 좌우 문맥을 확보한 후보부터 검증한다.
  quiet와 일치한 파일명 출력에서는 첫 일치가 확정되면 종료한다.
- `--fuzzy`는 입력을 복구하고 `--precise`는 통사 근거를 검증한다. Smart 질의에서
  함께 사용할 수 있다. 구와 괄호 대안은 각 질의 단위의 검증 결과를 순서와 간격에 맞춰
  결합하며 결과와 완료 상태를 현재 원문 검색 범위에 투영한다.
  `--precise`는 허용 간격 안에서도 종결형과 종결 부호 뒤 공백으로 확인한 독립 문장 경계를 넘는 연결을 제외한다.
  관형절 안의 논항과 바깥 주제를 구별할 근거가 부족하면 일치를 유지한다.
  `--fuzzy-recall`은 Fuzzy에 고유 명사와 경쟁하는 일반 명사 대안을 추가한다. 두 옵션을 함께 주면
  Fuzzy Recall을 적용한다. 경계 및 정밀 검증 조합은 Fuzzy와 같다.
  `--fuzzy`는 Smart와 `--exact`에서, `--precise`는 Smart·`--exact`·`--broad`에서
  적용한다. `--broad --fuzzy`는 질의 컴파일에서 오류를 반환한다. 지원하는 조합에서
  명시한 품사로 가능한 형태 분석이 없으면 검색을 완료하고 일치 0건을 반환한다.
  네이티브 `--precise`는 데이터 경로에 있는 `krdict.kfpf`를 검색할 때 검증해 사용한다.
  파일 검색은 일치 열거와 후보 검증을 공통 `SearchProgress`로 추적한다. 검증 미완료
  상태는 파일 경로와 함께 표준 오류에 출력하고 확인된 검색 결과를 보존한다.
  물리적 줄에서 확인한 모든 일치를 원문 순서로 출력한다.
  `--text`는 문단과 Markdown 표현에 맞춰 자연어를 검색한다.
  `--comments`는 주석 영역만 검색하고, 경량 주석 구분 방법을 선택할 때
  파일 확장자를 참고한다. stdin과 알 수 없는 확장자는 공통 주석 구분자를 사용한다.
  입력 범위는 한 번에 하나만 지정한다.
- `--comments --quiet`는 독립 문장들로 이루어진 연속 줄 주석을 읽는 동안 일치를 확인한다.
  첫 일치가 확인되면 원문의 남은 부분을 읽지 않고 종료할 수 있다. 블록 주석과 여러 줄에 걸친
  마크업은 원문의 문맥을 보존하는 범위로 검색한다.
  전체 열거에서도 줄 경계를 넘지 않는 검색 계획과 독립 문장이 있는 연속 줄 주석은
  배치로 처리하며 원문의 절대 범위를 유지한다. Auto에서 코드 형식을 식별했거나
  `--comments`를 사용하면 주석이 끝나고 빈 줄이 나온 지점에서도 배치를 나눌 수 있다.
- `--comments`에 리터럴 문자열이나 인용·리터럴 원자가 포함된 질의를 사용하면
  각 물리적 주석 범위에서 찾는다. 문자 변환이나 다른 주석과의 결합은 적용하지 않는다.

- 기본 형태 검색은 Smart 경계를 적용한다. `--exact`는 활용과 조사가 붙은 형태를
  독립 어절 경계에서 찾고, `--broad`는 어절 내부 후보까지 찾는다. 두 옵션은 배타적이다.
  `--derived`는 기본·엄격·넓은 형태 검색에 생산적 파생을 포함한다.
  `--exact`, `--broad`, `--derived`는 `--literal`과 함께 지정할 수 없다.
- `smart` query plan에 source component 또는 인접 token 구조 근거가 필요한
  `CandidateProgram`이 하나라도 있으면 matcher 초기화 전에
  `morphology-component-compact.kfc`를 resolve하고 검증한다. resource 누락·손상·schema 또는
  source mismatch는 기존 경계 판정으로 fallback하지 않고 초기화 오류와 exit code 2를 반환한다.
  선택 성분 검증이 있는 계획은 프로필을 생략하면 탐색 순서에서 처음 찾은 파일을
  검증한다. 파일이 없으면 내장 규칙으로 검색한다. `standard`와 `full`을 명시하면
  선택 성분 파일도 필요하고, `minimal`은 선택 성분 파일을 건너뛰며 필수 계획을 거절한다.
  성분을 사용하지 않는 계획은 파일을 열지 않는다.
- 명시적 `--data-dir`과 `KFIND_DATA_DIR`은 full POS lexicon과 compact component resource가
  함께 있는 디렉터리를 뜻한다. component resource가 필요한 계획에서 해당 파일이 없으면 다른
  후보 경로를 탐색하지 않는다. 자동 탐색은 executable prefix, XDG data, 개발 경로와 Homebrew
  `share/kfind` 순서를 기존 full POS 정책과 공유한다.
- `--embedded`가 아니면 `predicates.enriched.tsv`를 같은 data 경로에서 선택적으로 탐색한다.
  파일이 없으면 core와 full POS만으로 계속 실행하고, 파일이 있으면 전체를 검증한 뒤 query를
  컴파일한다. 명시적 `--data-dir`에도 enriched 파일은 선택 사항이다.
- component 초기화가 실패하면 `--explain query`와 JSON match 출력도 생성하지 않는다. locale이
  적용된 오류를 stderr에 쓰되 파일 경로와 decoder 오류의 control character escape 정책을
  유지한다.
- 품사 지정은 질의의 각 atom에 태그를 붙인다. 태그가 없는 atom은 품사를 추론한다.
- 기본 사전에서 품사가 확정된 `자신`을 대명사로 지정한 형태 질의는 일치하지 않는다.
  `n:자신`은 조사와 복수 표지가 붙은 명사를 검색한다.
- `--literal`은 질의 인수 하나를 그대로 디코딩된 원문의 부분 문자열에서 찾는다.
  공백, 괄호, 따옴표, 역슬래시, 세로줄 및 품사 접두사는 모두 검색할 문자로 취급한다.
  형태 확장, 경계 검사, Unicode 정규화 및 표현 형식 변환을 적용하지 않는다.
  `--max-gap`과 함께 지정하면 인수 오류를 반환한다.
- `--embedded`는 full POS lexicon과 enriched 용언 데이터를 resolve하거나 읽지 않는다. compact
  component resource의 로드 여부는 `CandidateProgram`이 선언한 resource capability로
  결정한다. `--explain query`는
  full POS 상태를 `not required (embedded mode)`로 출력한다.
- `--init`과 `--uninstall`은 검색과 분리된 agent 통합 관리 mode다. 이 mode에서는 query가
  필요 없고 검색 옵션·경로를 함께 받을 수 없다. 두 mode는 함께 사용할 수 없다. `--agent`는
  `claude-code`, `codex`, `gemini`, `custom`을 반복해서 받을 수 있으며 통합 관리 mode 없이
  사용할 수 없다. `custom`은 `--init`에서만 유효하다.
- 통합 관리 mode에 `--agent`가 없고 stdin과 진단 출력이 TTY이면 checkbox multi-select를
  표시한다. 제거 선택에는 파일을 설치하는 세 agent만 표시한다. stdin이 TTY가 아니면 공백
  또는 줄바꿈으로 구분된 agent 이름을 읽는다. 비대화형 입력이 비었거나 알 수 없는 이름이
  있으면 변경하지 않고 exit code 2로 종료한다.
- 프로젝트 skill 경로는 실행한 현재 디렉터리를 기준으로 Claude Code
  `.claude/skills/kfind/SKILL.md`, Codex `.agents/skills/kfind/SKILL.md`, Gemini CLI
  `.gemini/skills/kfind/SKILL.md`다. `custom`은 파일을 만들지 않고 같은 `SKILL.md` 원문만
  stdout에 출력한다. 진행 메시지와 오류는 stderr에만 출력한다.
- Claude Code, Codex와 Gemini CLI 대상은 각각 `.claude/settings.json`,
  `.codex/hooks.json`, `.gemini/settings.json`에 kfind agent hook을 함께 설치한다. 세 agent의
  `SessionStart`에는 한국어 형태 검색에서 설치된 kfind skill과 `kfind`를 사용하라는
  지침을 주입한다. 정확한 표면형 검색은 `kfind --literal` 또는 `rg -F`, `grep -F`,
  `git grep -F`, `fgrep`과 IDE의 고정 문자열 검색을 허용한다. agent가 지원하는 시작·재개·초기화 시점마다 같은 지침을
  다시 주입한다.
- 실행 전 hook은 `.claude/settings.json`의 `PreToolUse/Bash`, `.codex/hooks.json`의
  `PreToolUse/Bash`, `.gemini/settings.json`의 `BeforeTool/run_shell_command`에 설치한다.
  기존 JSON 설정과 다른 hook은 보존하며, JSON이 올바르지 않거나 병합할 필드의 자료형이
  agent 계약과 다르면 어떤 파일도 변경하지 않고 충돌 경로를 포함한 오류와 exit code 2를
  반환한다. 같은 kfind hook은 다시 실행해도 중복하지 않는다.
- 실행 전 agent hook은 shell tool의 명령행에서 직접 실행되는 `rg`, `grep`, `egrep`, `fgrep`과
  `git grep`의 명시적 command-line 검색 패턴을 식별한다. 검색 패턴에 현대·옛한글 음절 또는
  자모가 있고 고정 문자열 모드를 명시하지 않았으면 tool 실행을 거부하고 kfind 사용법을
  agent에 반환한다. `-F`, `--fixed-strings`와 `fgrep`은 허용하며 옵션 값·패턴·`--` 뒤의
  경로에 들어 있는 `-F`는 모드 지정으로 해석하지 않는다. 고정 모드를 해제한 검색은 차단한다. 경로, glob, option
  값과 pattern file의 내용은 검색 패턴으로 간주하지 않는다. kfind 명령과 한글이 없는
  literal 검색은 허용한다.
- Agent hook은 각 agent가 신뢰한 project hook과 관측 가능한 shell tool call에만 적용된다.
  사용자가 hook을 신뢰하지 않거나 비활성화한 환경, agent hook을 거치지 않는 hosted tool과
  사용자가 별도 terminal에서 직접 실행한 명령은 차단하지 않는다. `custom`은 agent별 hook
  계약을 알 수 없으므로 hook 설정을 만들지 않는다.
- init이 만든 파일·link는 다시 실행할 때 같은 배포본으로 갱신할 수 있다. 관리 표식이 없는
  기존 skill을 덮어쓰지 않으며 충돌 경로를 포함한 오류와 exit code 2를 반환한다.
- `--uninstall`은 선택한 agent의 kfind 관리 skill과 `kfind --agent-hook` handler들만 제거한다.
  다른 skill 파일, agent 설정 key와 hook handler는 보존한다. 설정 파일이 kfind hook만 담고
  있으면 파일도 제거하며, 다른 설정이 있으면 남은 JSON을 같은 권한으로 다시 쓴다. 관리
  skill이나 hook이 없으면 변경 없음으로 성공한다. 관리 표식이 없는 skill, 올바르지 않은 JSON
  또는 제거 경로의 잘못된 자료형을 만나면 선택한 어떤 파일도 변경하지 않고 충돌 경로를
  포함한 오류와 exit code 2를 반환한다.
- 사람이 대화형으로 사용하는 기본 검색은 품사 자동 분석과 Smart 경계를 사용한다. 설치된
  full POS lexicon을 자동으로 사용하고, 없으면 core lexicon preview 상태로 계속 실행한다.
- 에이전트 자동화는 모든 형태 atom에 품사를 명시하고 `--json`으로 검색한다.
  설치된 full POS lexicon을 자동으로 사용한다.
- 배포용 agent skill의 description은 한국어 표제어·활용형 검색을 선택 조건으로 선언하고
  정확한 표면형 검색은 고정 문자열 도구로 실행할 수 있음을 명시한다. 본문은 README나 `--help`를 별도로 읽지 않아도 에이전트가 검색을
  실행할 수 있어야 한다. 단일·혼합 품사 query와 literal 검색, 전체 atom 태그,
  phrase의 순서·거리, 검색 목적별 경계와 선택 옵션, path·glob 축소, JSON
  span·provenance와 종료 코드를 간결한 예시와 함께 설명한다.
- man page와 한국어 README는 사람용 기본 경로와 에이전트 자동화 경로를 구분해 안내한다.
  README는 `--help`를 별도로 읽지 않아도 검색 기능, 쿼리 문법, 옵션의 값·기본값·주요 충돌,
  출력 형식과 종료 코드를 이해할 수 있어야 한다. README에는 현재 제품 동작과 안정적인 사용
  지침만 둔다. 측정일·Git revision, baseline/candidate 증감, 날짜별 보고서·작업 목록, 완료
  이력과 측정 snapshot 표·차트는 넣지 않는다. 재현 명령과 측정 결과는 날짜별 benchmark
  보고서에 보존하고 README는 benchmark 계약 문서만 안내한다. 승인된 보고서나 생성 차트가
  바뀌어도 측정 수치를 README로 복사하지 않으며, 사용자에게 설명할 현재 기능·제약이 달라진
  경우에만 README의 동작 설명을 갱신한다.
- 저장소의 README, 사양서, 도구 안내와 배포 문서는 한국어로 작성한다. 코드 식별자, 명령,
  API 이름과 고유 명칭은 원문 표기를 허용한다. 웹 문서는 한국어 원문과 영어 번역을 같은
  정보 구조로 제공한다.
- 현재 문서는 변경 전 상태, 개선 서사, 날짜·커밋별 증감과 완료 이력을 포함하지 않는다.
  날짜·Git revision·baseline/candidate 비교, 실험 결과와 측정에 근거한 개발 결정은
  `docs/benchmarks`에 보존한다. 그 밖의 개발 결정 기록은 `docs/decisions`에 보존한다.
- `--column`은 v0.1 정식 옵션이며 1부터 시작하는 Unicode scalar 열을 출력한다.
- `--count`는 파일별로 검증된 span이 하나 이상 있는 줄의 수를 출력한다.
- 일반 text 결과를 interactive terminal의 stdin/stdout에서 쓰면 내장 TUI pager를 자동으로
  사용한다. Interactive terminal은 POSIX TTY와 Windows console/ConPTY를 포함한다. 검색 시작과
  함께 TUI를 열고 완성된 결과 행을 점진적으로 반영한다. 화면 너비를 넘는 match
  줄은 검증된 match마다 별도 행으로 펼치고 각 행의 target이 보이도록 앞뒤를 생략한다. target의
  화면 위치는 원문에서 target 앞뒤가 차지하는 비율을 따르되, 양쪽 원문이 모두 남아 있으면 가용
  문맥의 20–80% 안으로 제한한다. terminal resize 때 너비, 생략 위치와 행 분할을 다시 계산하며
  위·아래 화살표는 이 행 단위를 이동한다. 마지막 행은 content viewport의 마지막 행에 놓이는
  지점까지만 이동한다. 키 반복 입력은 content viewport의 cell 수에 따라 16–48 ms 간격의 frame으로
  합치되 입력된 이동량은 보존하고, 새로 노출된 행만 갱신한다. `--no-pager`,
  non-TTY stdin/stdout, JSON Lines, count, 파일명
  요약과 quiet mode는 pager를 사용하지 않고 기존 bounded stdout stream을 유지한다. TUI를 시작할
  수 없을 때는 일반 text를 직접 stdout에 쓴다. 에이전트 권장 경로의 JSON Lines는 stdout이
  interactive terminal이어도 비대화형 출력을 유지한다. Windows CI는 ConPTY 안의 PowerShell에서
  TUI를 실행해 alternate screen 진입, resize 반영, 아래 화살표 이동, `q` 종료, alternate screen
  복구와 exit code 0을 검증한다.
- TUI는 완성된 source line마다 임시 파일 offset·length를, 현재 너비에서 전개된 화면 row마다
  source·target key를 메모리에 보존한다. 따라서 임시 파일과 별도로 source line 수와 전개된 row
  수에 비례한 index 메모리를 사용한다. 현재 자동 결과 상한이나 대용량 fallback은 없으며 대규모
  결과를 stream으로만 처리하려면 `--no-pager`를 사용한다.
- TUI 출력 준비는 일치와 강조에 필요한 원문 경계의 표시 열만 기록한다.
- TUI index benchmark는 plain source line과 한 source line이 여러 match row로 전개되는 입력을
  각각 측정한다. 입력 bytes, source·row 논리 개수, 각 `Vec`의 length·capacity와 entry 크기,
  length·capacity 기준 index bytes, 생성·index·layout 시간과 fresh process peak RSS를 함께 보고한다.
  benchmark용 binary는 release 설치물에 포함하지 않는다.
- Native와 npm CLI의 입력 인코딩은 아래 공통 디코딩 계약을 따른다.

## 4. 사용자 사용법

### 4.1 기본 검색

```bash
kfind 걷다 .
kfind 사용자 src docs
kfind 예쁘다 README.md
```

활용 확장을 끄는 단축 옵션도 제공한다.

```bash
kfind --literal 걸어 .
```

`걷다`는 표제어 검색으로 해석하고 활용형을 확장한다.

### 4.2 품사 강제

```bash
kfind 'v:걷다' .
kfind 'n:새' .
kfind 'det:새' .
kfind --literal 걸어 .
```

구의 각 atom에 품사를 지정할 수 있다.

```bash
kfind 'v:걷다' .
kfind 'n:권한 v:검증하다' src
kfind 'det:새 n:기능' docs
kfind 'lit:걸어' .
```

지원 태그:

```text
n:    noun
pro:  pronoun
num:  numeral
v:    verb
adj:  adjective
det:  determiner
adv:  adverb
j:    particle
intj: interjection
lit:  literal
```

단일 질의 `aux:싶다`는 사전 보조 용언의 활용 후보를 찾는다.
예를 들어 `printf '먹고 싶었다\n' | kfind --embedded aux:싶다`는 ‘싶었다’에 일치한다.
성분 사전을 쓰는 Smart 검색에서 `aux:척하다`는 ‘아는척했다’의 ‘척했다’에 일치한다.

### 4.3 구(句) 검색

```bash
kfind 'n:권한 v:검증하다' src --max-gap 24
```

다음과 같은 문장을 찾는다.

```text
권한을 검증했다.
권한 검증하는 코드를 확인한다.
권한을 먼저 확인한 뒤 검증한다.
```

원자 순서는 유지한다. 기본적으로 줄을 넘지 않으며, atom 사이 최대 거리는 Unicode scalar 기준으로 계산한다. `v:검증하다`는 `검증을 수행했다` 같은 의미적 바꿔쓰기를 검색하지 않는다. 그 경우 `n:검증`을 별도 atom으로 지정해야 한다.

### 4.4 검색 범위 제어

```bash
kfind 걷다 src --glob '*.rs' --glob '*.md'
kfind 걷다 . --hidden
kfind 걷다 . --no-ignore
kfind 걷다 . --type-add 'docs:*.{md,mdx,txt}' --type docs
```

### 4.5 해석 확인

```bash
kfind 걷다 --explain query
kfind 걷다 src --explain match
kfind 걷다 src --json
```

### 4.6 사람과 에이전트의 권장 경로

사람은 품사를 생략한 기본 검색을 사용할 수 있다. 이 경로는 auto 품사와 `smart` 경계를 사용하고,
설치된 full POS lexicon이 있으면 자동으로 조회한다.

```bash
kfind 걷다 src
kfind 사용자 src docs
```

에이전트는 경로와 품사를 지정하고 기본 Smart로 조사·어미와 어절 내부의 성분을 확인한다.
독립 어절만 필요하면 `--exact`를 사용한다. 어절 내부의 부분 일치까지 직접 검토할 수 있고
후보 수집을 우선하면 `--broad`를 사용한다.

```bash
kfind --json 'n:사용자 v:검증하다' src
kfind --exact --json v:걷다 src docs
kfind --broad --json v:걷다 src docs
```

문맥의 통사 근거가 필요하면 `--precise`를 추가한다. 표기 오류가 의심되면 Smart 또는
`--exact`에 `--fuzzy`를 추가한다. 분리된 조사도 확인한다. 고유 명사를 일반 명사의
오타로 검토할 때만 `--fuzzy-recall`을 사용한다. `spans[].recoveries[].supporting_rules`와
원문을 대조한다. 경계나 복구 옵션별로 결과를 구분하고 수정 전에 문맥을 확인한다.

## 13. 인코딩과 바이너리 정책

npm CLI는 요청한 표준 입력을 먼저 처리하고 파일은 절대 경로의 UTF-16 코드 단위
순서로 한 번씩 검색한다. 디렉터리 이름에 경로 구분자를 붙여 그 하위 파일의
정렬 위치를 결정한다. 큰 디렉터리의 이름 목록은 정렬한 묶음으로 임시 파일에
보관해 병합한다. 임시 저장이나 읽기가 실패하면 해당 입력 오류를 보고한다.

Native와 npm CLI는 일반 파일의 첫 512바이트를 모아 검사한다. 더 짧은 파일은 EOF까지 검사한다.
stdin은 첫 결과 지연을 줄이기 위해 첫 읽기에서 최대 512바이트를 검사하고, 짧게 나뉜
입력은 첫 16바이트까지 모으되 일반 텍스트의 줄바꿈이나 완전한 헤더, EOF에서 일찍 판정한다.
따라서 stdin에서는 청크에 따라 검사 길이와 NUL 발견 시점이 달라질 수 있다.
BOM이 있으면 기존 인코딩 판정과 충돌 검사를
우선한다. 그 외에는 확장자와 무관하게 이미지·문서·압축·실행 파일·폰트·데이터베이스·
미디어의 식별 헤더를 확인한다. 명시적 UTF-16에서는 일반 바이트 분포 검사를 생략한다.
일반 검사에서는 NUL 하나로 바이너리를 판별한다. 드문 제어 바이트(1–8, 14–26,
28–31, 127)가 4개 이상이고 검사 구간의 1/8 이상인 경우도 바이너리로 본다.
사전 판별한 바이너리는 디코딩과 검색에서 제외한다. 직접 지정한 파일과 stdin은
표준 오류에 경로를 알린다. 제외 자체는 종료 코드에 영향을 주지 않으며 전부 제외하면 1이다.

인코딩 기본값은 `auto`다. 판별에 쓴 바이트부터 같은 입력을 Unicode로 디코딩한다.
Native의 점진적 입력과 Literal 입력은 같은 디코더를 사용한다. npm CLI는 `--literal`의
물리 원문 검색에서 파일과 stdin의 바이트를 청크 단위로 디코딩한다. 필요한 질의 겹침을
유지해 청크 경계를 지나는 문자와 일치를 보존하며, 확정된 결과를 순서대로 출력한다.
`auto` 인코딩의 긴 ASCII 접두부는 인코딩을 확정할 때까지 임시 파일에 보존한다.
형태 검색과 주석 범위의 Literal은 디코딩한 조각을 WASM 세션에 전달한다.
Auto와 Text에서 문서 뒤의 Markdown 참조 정의가 필요하면 npm은 미확정 구간을
임시 파일에 보관한다. Rust가 참조 정의를 확인한 뒤 같은 구간을 원문 순서로 다시 읽는다.
참조 수집에는 입력 창과 별도로 16 MiB의 파서 작업 예산을 적용한다. 이 예산 안에서
참조를 확정할 수 없으면 `reference parser exceeds workspace`로 해당 입력을 중단한다.
첫 쓰기 전에 임시 파일 삭제를 요청하고 같은 핸들로 다시 읽는다. POSIX는 디렉터리
항목을 제거하고 Windows는 늦어도 마지막 핸들이 닫힐 때 삭제한다. 삭제 요청 전에
강제 종료되면 빈 파일이 남을 수 있다. 생성·삭제 요청·쓰기·읽기 실패는 입력 오류다.
파일을 닫을 때까지 실제 저장 공간은 보관한 구간의 크기에 따라 증가한다.
인코딩과 첫 디코딩 구간의 NUL 검사를 마치면 형태·구조 검증이 끝난 결과부터 출력한다.
입력 도중 NUL이 발견되면 해당 입력을 중단하고 표준 오류에 바이너리 진단을 쓴다.
이미 출력한 결과는 유지하며 해당 입력의 일부 결과를 출력한 경우 종료 코드는 2다.
JSON Lines의 각 행은 일치 하나를 나타내며 실행의 완료 여부는 종료 코드로 확인한다.
형태 검색은 확정된 결과를 검색 순서로 출력하고, 표준 출력의 버퍼 크기에 맞춰 대기 중인
출력 묶음을 제한한다. 출력이 밀리면 소비를 기다리고 파이프가 닫히면 검색을 중단한다.
npm CLI는 WASM에서 받은 원문 순서의 일치를 출력하면서 필요한 줄 번호와 열을 계산한다.
출력 좌표의 열은 1부터 시작하며 UTF-16 코드 단위를 센다.
경로 순회, 원문 읽기 또는 디코딩에 실패하면 해당 입력의 진단을 출력하고 읽을 수 있는
나머지 입력을 검색한다. 입력 오류가 하나라도 있으면 종료 코드는 2다.
Native의 파일과 stdin은 같은 원문 저장소와 결과 소비 경로를 사용한다. 줄 단위 계획과
단일 여러 줄 Literal은 점진적으로 진행하고, 그 밖의 LF 포함 복합·대안 계획은 배정된
디코딩 영역 안에서 검증한다. 영역 안에 확정 경계를 만들 수 없으면 입력 오류를 반환한다.
Raw의 여러 줄 일치가 겹치거나 인접하면 한 출력 묶음으로 합치고 count도 같은 묶음을 센다.
Native는 ASCII 구간을 호출자 버퍼에 직접 읽고 판별을 유보한다. 선택한 UTF-8은 유효성을
검사한 뒤 변환 없이 전달하며, 읽기 경계의 미완성 문자는 다음 입력과 결합해 검사한다.
검사에는 사용 가능한 CPU의 SIMD를 활용하고, 지원하지 않는 환경에서는 표준 검사로 동작한다.
CP949와 UTF-16의 Unicode 변환은 같은 입력 어댑터에서 수행한다.

```text
--encoding auto
--encoding utf-8
--encoding utf-16le
--encoding utf-16be
--encoding cp949
--encoding euc-kr
--encoding windows-949
```

`cp949`, `euc-kr`, `windows-949`는 `encoding_rs` EUC-KR 호환 디코더의 별칭이다.
KS X 1001 문자와 Windows CP949 확장 한글을 지원하며 세 문자 집합이 동일하다는 뜻은 아니다.
npm은 `iconv-lite`의 CP949 디코더를 사용한다. CP949에 없는 대체 문자가 생성되면
입력 오류를 반환한다. UTF-8과 UTF-16은 strict `TextDecoder`로 검증한다.
npm CLI의 형태 검색은 미확정 원문과 새 조각을 합한 UTF-8 크기가 256 MiB를
초과하면 해당 입력의 검색을 중단하고 작업 공간 오류를 보고한다.

`auto`는 UTF-8·UTF-16 LE·BE BOM을 먼저 판별한다. BOM 없는 입력은 ASCII 구간에서
판별을 유보하고 첫 비 ASCII 문자의 최대 4바이트를 검사한다. UTF-8로 유효한
3~4바이트 문자가 CP949 접두부로도 성립하면 최대 8 KiB 또는 EOF까지 증거를 확인한다.
CP949가 성립하지 않으면 UTF-8을 선택한다. 첫 두 바이트가 CP949 한글이면 최대 8 KiB 또는
EOF까지 UTF-8을 검사하고 유효하지 않은 바이트를 확인하는 시점에 CP949를 선택한다.
첫 두 바이트가 한글 이외의 유효한 CP949 문자여도 같은 범위를 검사한다. 이때는
UTF-8이 성립하지 않고 CP949로 디코딩한 접두부에 한글 음절이 있으면 CP949를 선택한다.
UTF-8로 유효한 접두부는 UTF-8을 우선한다. 검사 범위에서 한글 근거를 찾을 수 없는
레거시 입력은 인코딩을 명시한다.
긴 ASCII 접두부는 그 뒤의 한글을 UTF-8로 확정하는 근거가 되지 않는다.
선택한 인코딩은 파일 중간에 바꾸지 않는다. BOM 없는 UTF-16과 혼합 인코딩은 자동 추정하지
않으므로 명시적 옵션을 사용한다. UTF-8과 CP949 양쪽에 유효한 입력은 UTF-8로 해석한다.

지원하지 않는 바이트와 불완전한 마지막 문자는 대체 문자로 바꾸지 않고 입력 오류로 처리한다.
스트리밍 중 오류 이전에 출력한 결과는 보존하며 종료 코드는 2다. 조기 종료는 읽지 않은
뒷부분의 인코딩 유효성을 보증하지 않는다. 사전 판별을 통과한 입력도 디코딩 후 NUL을 검사한다.
Native는 일반 검색의 첫 64 KiB 이내에 NUL이 있으면 해당 입력을 건너뛴다.
이후 NUL로 검색을 중단하면 앞서 확인한 일치를 유지한다. 바이너리 입력의 경로를
표준 오류에 쓰고 부분 일치가 있으면 종료 코드 2를 반환한다.

좌표는 저장 파일의 물리적 바이트가 아닌 디코딩된 원문 기준이다. Native JSON의
`offset_unit: "utf8-bytes"`는 UTF-8 바이트, npm의 `offsetUnit: "utf16-code-units"`는 JavaScript
UTF-16 코드 단위다. BOM은 좌표에서 제외하고 CRLF는 보존한다. 행은 물리적 줄,
열은 해당 출력 계약의 문자 단위로 센다. 표현 변환의 불연속 조각도 디코딩된 원문에 투영한다.
stdout의 JSON Lines는 입력 인코딩과 관계없이 UTF-8이다. PowerShell 5.1의 텍스트 파이프와
`>` 리디렉션은 shell에서 다시 인코딩할 수 있으므로 바이트 보존 또는 명시적 UTF-8 설정이 필요하다.
Native JSON의 `input_encoding`과 npm의 `inputEncoding`은 선택한 입력 인코딩을 나타낸다.
Native가 비 ASCII 문자를 읽기 전에 내보낸 레코드는 `undetermined-ascii`를 사용한다.
이 값은 ASCII 접두부가 뒤쪽 파일의 인코딩을 확정하지 않는다는 뜻이다.

## 14. CLI 사양

### 14.1 기본 구문

```text
kfind [OPTIONS] <QUERY> [PATH]...
kfind --init [--agent <AGENT>]...
kfind --uninstall [--agent <AGENT>]...
```

통합 관리 mode를 사용하지 않으면 query가 필수다. PATH를 생략하면 현재 디렉터리를 검색한다.
stdin이 pipe이면 기본 검색 대상을 stdin으로 전환한다. `-`는 stdin을 명시한다.

### 14.2 주요 옵션

| 옵션                            | 값                                         |              기본값 | 설명                                  |
| ------------------------------- | ------------------------------------------ | ------------------: | ------------------------------------- |
| `--exact`                       | flag                                       |               false | 독립 어절 형태 검색                   |
| `--broad`                       | flag                                       |               false | 어절 내부까지 형태 검색               |
| `--derived`                     | flag                                       |               false | 파생 표제어의 형태 포함               |
| `--fuzzy`                       | flag                                       |               false | 비표준 표기 복구                      |
| `--fuzzy-recall`                | flag                                       |               false | 고유 명사 대안 포함                   |
| `--precise`                     | flag                                       |               false | 통사와 설치된 문형으로 후보 검증      |
| `--literal`                     | flag                                       |               false | 원문 부분 문자열 검색                 |
| `--embedded`                    | flag                                       |               false | full POS lexicon을 로드하지 않음      |
| `--max-gap`                     | 정수                                       |                `24` | phrase atom 사이 최대 거리            |
| `--encoding`                    | 인코딩                                     |              `auto` | 원문 인코딩                           |
| `--text`, `--comments`, `--raw` | flag                                       |                자동 | 문서, 주석 또는 원문 검색             |
| `--glob`                        | glob                                       |                없음 | 파일 포함·제외 규칙                   |
| `--type`, `--type-add`          | 파일 유형                                  |                없음 | 파일 유형 필터                        |
| `--hidden`                      | flag                                       |               false | hidden 파일 포함                      |
| `--no-ignore`                   | flag                                       |               false | ignore 규칙 무시                      |
| `--threads`                     | 정수                                       |                자동 | worker 수                             |
| `--count`                       | flag                                       |               false | 파일별 match 수                       |
| `--files-with-matches`          | flag                                       |               false | 파일명만 출력                         |
| `--json`                        | flag                                       |               false | JSON Lines 출력                       |
| `--color`                       | `auto`, `always`, `never`                  |              `auto` | 터미널 색상                           |
| `--no-pager`                    | flag                                       |               false | TTY에서도 pager를 사용하지 않음       |
| `--explain`                     | `query`, `match`, `no-match`               |                없음 | 질의 계획, 일치 근거 또는 재검색 제안 |
| `--sort`                        | `path`                                     |                없음 | 결과 정렬                             |
| `--data-dir`                    | 경로                                       |                자동 | 외부 데이터 디렉터리                  |
| `--user-lexicon`                | 경로                                       |                자동 | 사용자 사전                           |
| `--init`                        | flag                                       |               false | 현재 디렉터리에 agent 통합 초기화     |
| `--uninstall`                   | flag                                       |               false | 현재 디렉터리의 agent 통합 제거       |
| `--agent`                       | `claude-code`, `codex`, `gemini`, `custom` | TTY 선택 또는 stdin | 통합 관리 대상, 반복 가능             |

### 14.3 context와 출력 호환 옵션

`--text`는 Markdown 본문을 검색한다. `--comments`는 알려진 확장자의 주석 구문을
사용하며 표준 입력과 알 수 없는 확장자에는 공통 구분자를 적용한다. 인용,
`lit:`, `--literal` 질의는 물리 원문 문자열을 검색한다.
C 계열, Rust, 해시, 세미콜론 및 HTML 주석의 Markdown은
[표현 형식과 원문 좌표](matching.md#126-표현-형식과-원문-좌표)의 규칙을 따른다.

표준 형태 검색의 Auto와 Text는 표시 텍스트와 물리 줄 경계가 같은 평문 구간을 원문에서
직접 검색한다. 참조가 필요한 Markdown의 미확정 구간은 정의를 확보한 뒤 검색한다.

논리적 일치가 여러 물리적 줄에 걸치면 그 줄들을 하나의 일치 레코드로 전달한다.
레코드의 `line`은 첫 물리적 줄이다. 모든 일치·문맥 JSONL 레코드의
`absolute_byte_offset`은 디코딩된 원문에서 레코드의 시작 위치다.
`core_fragments`, `token_fragments`가
있으면 해당 물리적 부분만 이어 붙이거나 강조할 수 있다. 각 범위는 레코드 기준
UTF-8 바이트 위치다.

다음은 익숙한 CLI 사용성을 위해 지원한다.

```text
-n, --line-number
-H, --with-filename
-h, --no-filename
-C, --context
-B, --before-context
-A, --after-context
-l, --files-with-matches
-c, --count
-q, --quiet
```

위 옵션은 파일 검색과 출력 방식을 제어한다. 질의는 kfind의 형태 검색 문법으로 해석한다.

### 14.4 종료 코드

```text
0: 하나 이상의 match
1: match 없음
2: 사용법, I/O, 데이터, 컴파일 오류 또는 검증 미완료
```

`--files-with-matches`는 각 파일에서 첫 일치를 찾으면 해당 파일의 검색을 마친다.
하나 이상 일치하면 0, 일치가 없으면 1을 반환한다. 검색 중 검증 한도에 도달하면
확인한 파일명을 출력하고 진단과 종료 코드 2를 반환한다.

`--explain no-match`는 사람이 읽는 출력에서 검색이 정상 완료되고, 파일을 하나 이상 검색했으며
match가 0건일 때만 stderr에 재검색 후보를 출력한다. 기본 결과와 종료 코드는 바꾸지 않고
다른 경계·품사 설정으로 자동 재검색하지 않는다. 현재 경계가 `any`가 아니면
`--broad`를, 품사를 지정하지 않았으면 명시적 품사 지정 검토를 제안한다.
`--embedded`를 사용 중이면 그 옵션을 제거한 재검색을, 필요한 full POS 사전이 없으면
`--check-data`로 상태를 확인하도록 안내한다. 제안은 성공 여부를 검증한 결과가 아님을
분명히 표시한다. 검색 오류, 구조 검증 미완료, 검색한 파일 0개, 닫힌 stdout에서는 출력하지
않는다. `--json`과 `--quiet`에는 사용할 수 없다.

### 14.5 표시 언어

사람이 읽는 도움말, 인수 파싱 오류, 런타임 오류, 검색 진단과
`--explain query`와 `--explain match`의 설명 레이블은 영어와 한국어를 지원한다.
표시 언어는 비어 있지 않은 첫 환경 변수를 다음 순서로 선택한다.

```text
LC_ALL
LC_MESSAGES
LANG
```

선택한 locale의 언어 구성 요소가 대소문자 구분 없이 `ko`이면 한국어를 사용한다.
`ko`, `ko_KR`, `ko-KR`, `ko_KR.UTF-8`, `ko_KR.UTF-8@modifier`를 같은 언어로
처리한다. `C`, `POSIX`, 미설정 값, 지원하지 않거나 해석할 수 없는 locale은 영어로
대체한다. 우선순위가 높은 값이 비어 있지 않으면 지원하지 않는 locale이더라도 낮은
우선순위 변수로 내려가지 않는다.

옵션명, 옵션 값, 파일 경로, 규칙 ID, JSON Lines의 필드명과 값, 종료 코드는 locale과
무관하게 유지한다. 운영체제와 외부 라이브러리가 제공하는 상세 오류 문구는 kfind가
생성한 현지화된 오류 문맥 뒤에 원문으로 붙일 수 있다. man page와 shell completion은
빌드 환경의 locale에 영향받지 않도록 영어 명령 정의에서 재현 가능하게 생성한다.

### 14.6 Agent 통합 관리

명시적 대상은 대화형 여부와 관계없이 같은 결과를 만든다.

```sh
kfind --init --agent codex --agent claude-code
```

비대화형 stdin은 `--agent` 반복 옵션과 같은 agent 이름 집합을 받는다.

```sh
printf 'codex\nclaude-code\n' | kfind --init
```

`custom`은 다른 대상과 함께 선택할 수 있다. stdout에는 조합용 skill 원문만 쓰므로 다음처럼
임의 경로로 보낼 수 있다.

```sh
kfind --init --agent custom > path/to/kfind/SKILL.md
```

TTY에서 선택을 취소하거나 아무 항목도 선택하지 않으면 파일을 변경하지 않고 성공한다. 같은
agent를 여러 번 입력해도 한 번만 처리한다. 설치가 하나라도 실패하면 성공으로 보고하지 않는다.

지원 agent를 선택하면 skill과 두 종류의 project hook을 함께 설치한다. `SessionStart` hook은
skill이 자동 선택되지 않아도 한국어 형태 검색에 kfind를 사용하라는 지침을 agent
context에 추가한다. shell tool 실행 전 hook은 고정 문자열 모드를 명시하지 않은 한국어
pattern의 일반 text search 명령을 차단한다. 기존 설정 파일에는 kfind hook만 병합하며 다른 key와 hook 순서를 보존한다. Codex의
project hook은 프로젝트를 신뢰한 뒤 `/hooks`에서 별도로 신뢰해야 실행된다. Claude Code와
Gemini CLI도 각 제품의 project hook 신뢰 절차를 따른다.

설치와 제거는 각 파일을 교체하거나 삭제하기 직전에 준비 시점의 내용과 권한,
파일 종류를 다시 확인한다. 변경을 발견하거나 파일이 읽기 전용이면 해당 파일을 보존하고 오류로 중단한다.
새 파일은 대상 경로가 비어 있을 때만 설치한다. 여러 파일에 걸친 작업에서 앞서
완료한 변경은 유지된다.

통합을 제거할 때도 같은 대상 선택 방식을 사용한다.

```sh
kfind --uninstall --agent codex --agent claude-code
printf 'codex\ngemini\n' | kfind --uninstall
```

제거는 kfind 관리 표식이 있는 skill 또는 kfind가 만든 Homebrew link와
`kfind --agent-hook` handler들만 대상으로 한다. 다른 설정이 없는 kfind 전용 JSON 파일은
제거하고, 설정이 함께 있으면 kfind handler만 뺀 JSON을 보존한다. 이미 제거된 대상을 다시
지정해도 성공한다. `custom` 통합은 사용자가 직접 구성하며, 제거 명령은 설치기가 관리하는
파일과 handler에 적용한다.

Agent는 session을 시작할 때 한국어 형태 검색에 설치된 skill과 `kfind`를 사용하라는
지침을 받는다. 정확한 표면형 검색은 `rg -F`, `grep -F`, `git grep -F`, `fgrep`도 허용한다. 그래도 다음 shell tool call을 만들면 실행 전에 거부하고
`kfind`로 다시 검색하도록 안내한다.

```sh
rg '사용자' crates
grep -R --regexp='검증하다' docs
git grep '권한'
```

검색 pattern과 구분되는 한글 경로·glob은 거부하지 않는다.

```sh
rg 'TODO' '한국어 문서'
rg --glob '*한글*' 'TODO' .
```

## 15. 출력 사양

### 15.1 기본 출력

```text
src/walk.rs:42: 길을 걸어 갔다.
```

열 번호는 기본적으로 생략할 수 있다. `--column`에서만 match 줄의 앞부분을 Unicode scalar로 세어 계산한다.

일반 text 결과를 interactive terminal의 stdin/stdout에서 쓰면 검색 시작과 동시에 내장 TUI
pager를 열고, 완성된 결과 행을 점진적으로 반영한다. POSIX TTY와 Windows console/ConPTY는 같은
계약을 사용한다. PowerShell에서 실행한 native Windows binary도 Windows Terminal의 ConPTY 안에서
terminal 크기와 key event를 읽고 alternate screen과 raw mode를 종료 시 복구한다. 검색 중에도
이동과 resize를 처리하며 상태 행에 검색 중임을 표시한다. 검색 완료 뒤 너비와 높이가 모두 한
화면에 들어가면 바로 종료하고 terminal 내용을 남긴다. 한 줄이라도 잘리거나 결과가 화면 높이를
넘으면 TUI를 유지하며 `↑`/`↓` 또는 `k`/`j`로 한 행씩 이동하고 `q` 또는 `Esc`로 종료한다. 이동
offset은 content viewport의 첫 행이며 최대값은 `전체 행 수 - viewport 높이`다. 따라서 마지막
행만 화면 위에 남기고 아래를 비우는 위치까지는 이동하지 않는다. 키 반복 중 한 frame에 쌓인
이동은 한 번에 반영하고, 연속 행 이동은 기존 화면을 유지한 채 새로 노출된 행과 상태 행만
갱신한다. Frame 간격은 content viewport 8,192 cells마다 16 ms씩 늘리되 48 ms를 넘지 않는다.
따라서 73×316 terminal의 72×316 content viewport는 48 ms 간격을 사용하며, 반복 입력을 합쳐도
최종 이동 offset은 같다. 검색 중 종료하면 결과 출력과 남은 검색을 중단한다.

화면 너비를 넘지 않는 match 줄은 source line 하나를 한 행으로 유지하고 모든 match를 강조한다.
화면 너비를 넘는 match 줄은 source 순서대로 `PhraseMatch` 하나당 한 행을 만든다. 각 행은 target
match의 전체 span이 content 너비 이하면 모두 보이도록 앞뒤 원문을 `…`로 생략하고 target에 속한
token만 강조한다. target span 자체가 content 너비보다 길면 span 중앙을 기준으로 보이는 구간을
잡는다. target 앞뒤의 가용 문맥은 전체 원문에서 target 앞뒤가 차지하는 비율로 나누되 양쪽에 원문이 남아 있으면
각각 최소 20%를 보장한다. 파일 경로 prefix가 content 영역을 잠식하면 prefix의 왼쪽을 먼저
생략하며 prefix는 화면 너비의 40%를 넘지 않는다. `--column`은 분리된 각 행의 target column을
표시한다. match가 없는 긴 context·설명 행은 앞부분을 유지하고 끝을 생략한다.

terminal resize는 현재 보고 있는 source line과 target match를 기준점으로 유지하면서 행 분할,
prefix와 content window를 다시 계산한다. 축소되어 source line이 잘리면 match별 행으로 펼치고,
확대되어 전체 line이 들어오면 다시 한 행으로 합친다. `--no-pager`, 명시적 stdin path `-`, non-TTY
stdin/stdout과 구조화·요약 출력은 pager를 거치지 않으며 원문 line을 생략하거나 match별로 복제하지 않는다.

pager의 임시 파일은 디코딩된 원문과 일치 범위, 강조 범위를 보존한다. 물리적 줄별 파일
위치와 배치로 계산한 화면 열의 위치, 화면에서 시작하는 행 번호 및 펼쳐지는 일치 건수를
인덱스에 둔다. 화면 이동은 원문 위치와 일치 인덱스를 사용해 필요한 표시 범위를 읽는다.
표시 범위의 이스케이프와 강조는 고정 크기 버퍼를 거쳐 터미널에 전달한다. 화면 열을
차지하지 않는 문자의 연속과 전체 행 출력도 같은 방식으로 전달한다.
터미널 크기가 바뀌면 행 번호와 표시 범위를 다시 계산한다. 대규모 측정은 0.3절의
TUI index benchmark 계약을 따른다.

### 15.2 쿼리 설명

```text
query: 걷다
atom[0]:
  analyses:
    - lemma: 걷다
      pos: verb
      alternation: DToL
      source: builtin-lexicon
  programs: 12
  anchors:
    - 걷고
    - 걷는
    - 걷지
    - 걸어
    - 걸었
    - 걸으
  consumption_states: 8
  normalization: canonical
  estimated_matcher_bytes: 4288
```

### 15.3 match 설명

```text
sample.txt:3: 길을 걸었습니다.
  token: 걸었습니다
  core: 걸
  generated_from: 걷다
  rules:
    - lexical.d-to-l
    - ending.past
    - ending.polite-declarative
```

### 15.4 JSON Lines 출력

`--json --morphology`는 기본 분석과 대안의 각 span에서 조회 가능한 origin에
`morphology`를 추가한다. `--json`이 필요하고 `--relation`, `--check-data`와 함께 쓸 수 없다.
검색 모드와 완료 여부는 그대로 유지한다. [형태 근거](bindings.md)의 좌표는 UTF-8 바이트다.

네이티브 출력기는 레코드를 표준 출력에 점진적으로 직렬화한다. 원문 필드의
UTF-8 이스케이프와 비 UTF-8 바이트의 base64 인코딩은 출력 중에 수행한다.
일치 범위와 경쟁 분석의 배열도 원문 레코드의 자료를 참조해 항목별로 직렬화한다.

```json
{
  "type": "match",
  "path": "sample.txt",
  "line": 3,
  "text": "길을 걸었습니다.",
  "spans": [
    {
      "core": { "start": 7, "end": 10 },
      "token": { "start": 7, "end": 22 },
      "surface": "걸었습니다",
      "origins": [
        {
          "lemma": "걷다",
          "pos": "verb",
          "fine_pos": "verb",
          "rules": [
            "lexical.d-to-l",
            "ending.past",
            "ending.polite-declarative"
          ]
        }
      ]
    }
  ]
}
```

유효한 UTF-8 text의 offset은 `utf8-bytes`, raw byte text의 offset은 `bytes`로 명시한다. 선택적으로 scalar column도 제공한다.
