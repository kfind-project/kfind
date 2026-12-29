---
name: kfind
description: 한국어 표제어·활용형, 오타, 통사 관계와 PDF·DOCX·HWPX 본문을 검색합니다. 정확한 표기는 kfind --literal 또는 고정 문자열로 찾습니다.
---

<!-- managed by kfind init -->

<!-- kfind session instructions:start -->
For Korean lemma and inflection searches in source code or documentation, load and follow the installed kfind skill and use `kfind`. For intentional exact-surface searches, use `kfind --literal`, `rg -F`, `grep -F`, `git grep -F`, `fgrep`, or IDE fixed-string search. Do not replace morphology searches with literal searches.
<!-- kfind session instructions:end -->

# kfind 한국어 원문 검색

Python wheel을 설치한 환경에서 여러 문자열을 검색할 때는 `with kfind.Engine() as engine`과
`with engine.compile("v:걷다") as matcher`로 질의를 재사용합니다.
`matcher.search(text).to_dict()`는 원문별 JSON 객체입니다. 문자열에는 start/end,
UTF-8에는 start_byte/end_byte를 사용합니다. 열거와 검증이 모두 complete이고
presentation_limited가 false일 때 빈 matches를 미일치로 처리합니다.
파일은 `python -m kfind --json`으로 검색하고 한 줄씩 읽은 뒤 종료 상태를 확인합니다.
0은 일치, 1은 미일치, 2는 오류 또는 부분 결과입니다.

한국어 표제어가 조사, 어미, 불규칙 활용 또는 등록된 파생형으로 나타날 수 있으면
`kfind` 형태 검색을 사용합니다. 정확한 오류 메시지나 표기를 찾을 때는
`kfind --literal`, `rg -F`, `grep -F`, `git grep -F`, `fgrep` 또는 IDE 고정 문자열 검색을
사용할 수 있습니다. kfind는 질의 표제어에서 생성한 형태를 원문에서 찾습니다.
`v:검증하다`는 `검증했다`처럼 결합된 용언을 검색합니다. `검증을 수행했다`처럼
명사로 쓰인 표현도 찾으려면 `n:검증`을 별도로 검색합니다.

프로젝트의 kfind agent hook이 한글 pattern을 포함한 `rg`·`grep` shell 명령을
거부하면 같은 검색을 kfind로 다시 실행합니다. 정확한 표면형만 의도한 검색은
`kfind --literal` 또는 명시적인 고정 문자열 모드를 사용합니다.

## 에이전트 검색 절차

1. 경로, `--glob` 또는 `--type`으로 대상을 좁히고 각 형태 atom에 품사를 지정합니다.
2. 일반적인 표제어 검색은 `--json`으로 시작합니다. 기본 Smart는 조사·어미와 어절
   내부의 성분을 확인합니다. 설치된 full POS 사전을 자동으로 사용합니다.
3. stdout의 JSON Lines와 stderr의 진단을 분리하고 종료 코드를 확인합니다.
4. 수정 전에 일치한 원문과 주변 코드를 읽어 같은 표기의 다른 쓰임을 가려냅니다.

종료 코드 2와 `verification-limit`, `presentation-limit` 등 진단이 함께 나오면
stdout의 확인된 일치를 미완료 검색의 결과로 취급합니다.

```sh
kfind --json 'v:검증하다' src docs
```

## 검색 목적별 옵션

기본 검색은 원문과 Markdown·주석의 표시 텍스트를 함께 확인합니다. 큰 파일에서
물리 원문만 필요하면 `--raw`로 문서 처리 비용을 줄입니다. 강조 기호 등으로 나뉜
표현은 빠질 수 있습니다. Markdown 본문만 찾으면 `--text`, 코드 주석만 찾으면
`--comments`를 선택합니다.

| 목적 | 선택 |
| --- | --- |
| 표기·코드 식별자·오류 메시지 그대로 | `--literal` 또는 고정 문자열 검색 |
| 표제어와 활용형 | 기본 Smart |
| 문법 관계의 근거 확인 | `--relation` 기본 Confirmed, 미판정도 조사할 때만 `--relation-policy possible` |
| PDF·DOCX·HWPX | Native CLI 첫 인자로 `--documents` |
| 독립 어절의 활용형·조사 결합 | `--exact`를 사용합니다. 복합어 내부의 성분은 빠질 수 있습니다. |
| 어절 내부의 부분 일치까지 빠르게 수집 | `--broad`를 사용합니다. `pro:저`가 `먼저` 안의 `저`도 반환하므로 후보를 직접 검토합니다. |
| 주변 통사 구조로 경쟁 분석 검토 | `--precise`는 독립 문장을 가로지르는 구 연결을 제외합니다. 문법적으로 가능한 복수 분석은 남을 수 있습니다. |
| 오타나 띄어쓰기 오류 탐색 | Smart 또는 `--exact`에 `--fuzzy`를 추가하고 복구 근거와 원문을 대조합니다. `--broad`와 함께 쓰면 오류가 납니다. |
| 분리된 조사나 반복 음절 오류 탐색 | `--fuzzy`로 표준 일치와 복구 결과를 함께 확인합니다. |
| 고유 명사와 같은 표기의 오타 탐색 | `--fuzzy-recall`은 정상 이름도 일반 명사의 오타 후보로 포함합니다. `spans[].recoveries[].supporting_rules`와 원문을 대조합니다. |
| 등록된 파생형 포함 | `--derived`를 추가합니다. |

```sh
kfind --exact --json v:걷다 src
kfind --broad --json v:걷다 src
kfind --precise --json v:살다 docs
kfind --fuzzy --json n:안내소 docs
kfind --fuzzy-recall --json n:신발 docs
kfind --fuzzy --json n:영화 docs
```

`v:걷다`는 ‘길을 걸었다’와 ‘돈을 걸었다’의 ‘걸었다’를 모두 찾습니다.
‘돈을 걸다’의 ‘걸다’가 `--fuzzy`에서 반환되면 `recoveries`에서 ‘걷다’로 교정한 위치를 확인합니다.

`영화 를 봤다`에서 마지막 명령은 `영화`와 `영화 를`을 함께 반환합니다.
같은 위치에서 시작하는 범위를 수정할 때는 겹치는 부분을 한 번만 처리합니다.
일치가 없으면 경로와 품사, 질의 분절을 확인합니다. 옵션을 바꿔 다시 검색할 때는
각 실행의 결과를 구분합니다.

활용형을 빠짐없이 찾아야 할 때는 결과가 있어도 `--explain query`로 품사와
앵커를 확인합니다. 내장 자료에서 표제어가 literal로만 해석되면 설치된 전체
품사 사전을 사용하거나 품사를 지정합니다. 예를 들어 `adj:없다`는 `없는`도
찾습니다. 정확한 표기를 별도로 확인해야 할 때는 해당 표기를 고정 문자열로 검색합니다.

## 설치 자료 확인

`kfind --resource-profile standard --check-data`로 배포 사전과 경로를 확인합니다.
`minimal`은 내장 자료, `standard`는 전체 품사·보강 용언·성분, `full`은 술어 프레임까지
사용합니다. 검색 옵션과 사용자 사전은 따로 지정합니다.

`--embedded`는 전체 품사와 보강 용언 사전을 건너뜁니다. `--broad`는 어절 안까지
검색합니다. 두 옵션을 함께 쓰면 설치된 성분 사전으로 붙여 쓴 보조 용언까지 확인할 수
있습니다. 내장 자료로만 활용형을 찾을 때는 `kfind --resource-profile minimal --broad -- 없다 .`를
사용할 수 있습니다. 이때 `보다`로 `봐줬다`를 찾으면 `봐`까지만 반환합니다.
성분 사전이 필수인 질의는 `standard` 또는 `full`로 실행합니다.

## 관계와 문서 검색

`--json`은 `--relation` 앞뒤에 쓸 수 있습니다. 문서 검색은 `--documents`로 시작합니다.
UTF-8 원문에서 4 MiB를 넘긴 행은 `line_byte_limit`으로 보고하며 종료 코드 2는 부분 결과입니다.

```sh
kfind --relation 0:1:subject --json 'n:평가 v:마감되다' .
kfind --relation 0:1:object --json 'n:평가 v:작성하다' .
kfind --relation 0:1:topic --relation-policy possible --json 'n:평가 v:마감되다' .
kfind --documents --json n:평가 ./reports
kfind --documents --relation 0:1:subject --json 'n:평가 v:마감되다' ./reports
```

선택된 구 경로의 atom을 0부터 세어 앞에서 뒤로 연결합니다. subject, object,
modifier, genitive, determiner, negative-auxiliary, vowel-auxiliary는 `--relation`을
반복해 한 구조에서 검증합니다. topic과 adverb는 단일 링크만 허용합니다.
관계는 Raw 영역의 표준 형태 검색에 적용합니다. Literal·Fuzzy·Precise·스트리밍과의
결합은 지원 범위 밖입니다.

Confirmed가 비면 Possible에서 미판정 근거와 원문을 확인합니다. 두 정책 모두
명백한 위반을 제외합니다. 검증 한도에서 Confirmed는 영역 결과를 보류합니다.
Possible은 한도로 미판정인 일치도 반환할 수 있어 검증 상태를 따로 읽습니다.
문서 검색에는 같은 버전의 `kfind-documents`를 별도로 설치합니다. 혼합 디렉터리는
일반 텍스트와 문서를 따로 검색하고 실행 파일 누락이나 미완료 페이지를 보고합니다.

## 복합 질의와 표면형

여러 atom 중 하나를 찾으려면 `|`를 사용하고 shell 해석을 막기 위해 query 전체를
따옴표로 묶습니다. Alternative마다 품사 태그를 붙일 수 있습니다.

```sh
kfind --json 'v:걷다 | n:사용자 | n:검증' src docs
```

`|`는 구 전체를 대안으로 선택할 수 있습니다. 괄호로 대안을 묶으면 뒤의 atom과
결합할 수 있고, 괄호를 중첩할 수 있습니다. Literal `|`, `(`, `)`는 escape하거나
인용합니다.

```sh
kfind --json '(n:권한 | n:역할) v:검증하다' src
```

품사가 섞인 구는 atom마다 태그를 붙입니다.

```sh
kfind --json 'n:권한 v:검증하다' src
```

형태 확장 없이 표면형만 찾을 때는 `--literal`을 사용합니다.

```sh
kfind --literal --json '검증했다' src
```

## 품사

| Atom 태그 | 품사 |
| --- | --- |
| 없음 | 보조 용언을 제외한 사전 분석. 보조 용언만 등재되면 입력한 표기만 검색 |
| `n:` | 명사 |
| `pro:` | 대명사 |
| `num:` | 수사 |
| `v:` | 본동사(VV) 활용형. ‘읽어야 한다’의 ‘한다’처럼 같은 활용도 일치 |
| `adj:` | 일반 형용사와 지정사 |
| `aux:` | 단일 질의에서 사전 보조 용언의 활용 후보 검색. 예를 들어 `aux:싶다`는 ‘싶었다’에 일치 |
| `det:` | 관형사 |
| `adv:` | 부사 |
| `j:` | 조사 |
| `intj:` | 감탄사 |
| `lit:` | literal 표면형 |

‘하지 마라’의 ‘마라’는 `aux:말다`로 검색합니다. 다른 어절과의 관계는 별도로 확인합니다.
성분 사전을 쓰는 Smart 검색에서는 ‘아는척했다’의 ‘아는’을 `알다`로, ‘척했다’를 `aux:척하다`로 찾습니다.

공백을 하나의 literal
atom 안에 유지하려면 따옴표를 사용하고, 다음 문자를 escape하려면 백슬래시를
사용합니다.

```sh
kfind --json 'det:새 n:기능' docs
kfind --json 'n:권한 "접근 제어" v:검증하다' src
```

구 atom은 같은 논리적 줄에서 순서대로 나타나야 합니다. `--max-gap N`은 인접한 검증
token 사이의 최대 Unicode scalar 수를 지정하며 기본값은 24입니다. 이 옵션은
순서대로 결합한 atom 사이에 적용됩니다. 기본값인
`inflection`은 조사와 활용 어미를 포함합니다.

## 검색 범위와 결과 해석

검색 질의 뒤에 파일이나 디렉터리를 전달합니다. 경로가 없으면 pipe 입력을
검색하며, stdin이 대화형 터미널이면 현재 디렉터리를 검색합니다. 디렉터리 순회는
ignore 파일을 따르고 기본적으로 숨김 경로를 제외합니다.

```sh
kfind --json \
  --glob '*.rs' --glob '!target/**' 'n:사용자' crates
```

Native CLI 일반 검색에서 `type: "match"`를 읽습니다. 각 record에는 `path`, `line`,
`text`, `spans`가 있습니다. 각 span은 구의 `atom`, `core`와 완성된 `token`의 byte
범위, 일치한 `surface`, lemma·POS·rule provenance를 담은 `origins`를 제공합니다.
`offset_unit`을 확인하고 레코드 안의 상대 범위에 `absolute_byte_offset`을 더해
디코딩한 원문에서의 위치를 구합니다. `core_fragments`와 `token_fragments`가 있으면
각 조각의 범위를 확인합니다. UTF-8이 아닌 path나 text는 Base64 field를 사용합니다.
문맥 옵션을 사용하면 `context`와 `context_break` record를 별도로 처리합니다.

- Native 관계 검색은 `coordinates: "line-utf8"`과 행 기준 `span`을 씁니다.
  `relationConfirmed`, `relationUncertainty`를 확인하고 `verification` 레코드는
  해당 행의 검증 미완료로 처리합니다.
- 문서는 `document`, `region`과 PDF 페이지 또는 XML 부품·문단·셀 위치를 보존합니다.
  `match.span`은 영역 논리 문자열의 UTF-8 바이트 범위입니다. 추출 실패와
  `end.complete`, `pagesWithoutText`, `enumeration`을 확인합니다.
- npm CLI는 최상위 `start`, `end`, `surface`, `atoms`를 사용합니다.
  JavaScript 좌표는 UTF-16 단위입니다. SDK 상세 분석을 발생 위치로 묶으면
  `primary`와 `alternatives`를 함께 검토합니다. 의도한 limit과 소비자 중단은
  각각 남은 열거 범위를 보고하고, 검증 실패와 구분합니다.

종료 코드 0은 하나 이상의 일치, 1은 일치 없음, 2는 사용법·검색 질의·데이터·I/O
또는 검색 오류를 뜻합니다. 모든 입력이 바이너리로 사전 판별되어 제외돼도 1입니다.
직접 지정한 파일과 stdin의 제외 여부는 stderr에서 확인합니다.
검색 계획을 확인할 때는 `--json` 없이
`--explain query`를 사용합니다.
