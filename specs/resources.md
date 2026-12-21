# 규칙 데이터와 사전

이 문서는 [kfind 기술 사양서](kfind.md)의 현행 규범적 계약이다.

## 0. 제품 계약

이 절은 뒤의 일반 설명보다 우선한다.

### 0.1 규칙 데이터와 품질 기준

- v0.1의 필수 형태 범위는 [9.5절의 활용표](matching.md), [19.2절의 필수 테스트](verification.md), [23절의 인수 기준](kfind.md)을 모두 포함한다.
- gold corpus에 포함된 현재 평서형 `-ㄴ다/는다`와 상태 용언의 `-다`, 회상 관형형 `-던`, 양보 연결형 `-더라도`, 과거 관형 연쇄 `-았/었을`, 과거 의문 종결 연쇄 `-았/었느냐`, `-았/었느냐는`, 이유 연결형 `-(으)니`, 인용 연결형 `-다고`, 현재 서술형 인용·회상·조건 연쇄, 전망 종결형 `-(으)리라`와 인용 연쇄 `-(으)리라고`, 의도 연결형 `-(으)려고`, 상태 변화 보조 용언 `-아/어지다`, 진행 방향 보조 용언 `-아/어가고`, `-아/어가야`도 v0.1의 제한된 continuation vocabulary에 포함한다.
- 실제 코퍼스에서 확인된 해요체 과거형 `-았어요/-었어요`, 지정사 `이다`의 높임 평서형
  `입니다`와 인용·관형·대조·나열형 `이라고`·`이라는`·`이지`·`이며`, 부정 지정사 `아니다`의
  연결형 `아니라`도 v0.1의 제한된 continuation vocabulary에 포함한다. 지정사 확장은 이 네
  완성형만 직접 생성하며 무표면 축약 `겁니다`와 비표준 `이예요`를 합치지 않는다.
  의존 명사 `것`과 그 구어형 `거`의 검색에서는 앞말이 관형형일 때
  서술격이 생략된 `겁니다`와 `겁니까`를 어절 전체로 반환한다.
- 어미, 조사 연쇄, 파생 규칙은 저장소에서 버전을 관리하는 `data/rules` 파일의 목록과 전이를
  기준으로 삼는다. 목록 밖 조합은 생성하지 않는다.
- 해라체 의문 종결형 `-니`는 사전 어간과 높임·과거·추측 선어말 어미에서 이어지는
  종결 어미로 등록한다.
- full POS lexicon은 `mecab-ko-dic 2.1.1-20180720`의 Apache-2.0 데이터를 bootstrap 원본으로 사용한다. 빌드 시 표제어와 품사만 추출하고, 런타임 문장 분석 데이터와 알고리즘은 포함하지 않는다. `Inflect`와 `Preanalysis` 행은 제외하며, 문맥용 지정사 표면형은 표제어로 승격하지 않고 `VCP=이`, `VCN=아니`만 기본형으로 정규화한다.
- 표면형·품사·연결 ID·비용이 다른 어간의 `Inflect` 행과 일치하는 용언 행은 독립 표제어
  여부를 고정 사전 원본과 대조한다. 해당 품사의 독립 표제어 근거가 없는 것으로 확인된 원본
  행은 full POS 추출에서 제외한다. 같은 표기의 다른 품사와 근거가 확인된 동형 표제어는 유지한다.
- full POS lexicon의 용언 품사 후보도 POS 전용 산출물에 보존한다. 동일 표제어와 coarse 품사에
  core 또는 enriched 용언 분석이 하나라도 있으면 그 coarse 품사의 full POS 규칙형 분석은
  추가하지 않는다. 다른 coarse 품사는 보존한다. 그 밖의 용언은 해당 품사와 일치하는 생산적
  접미 규칙을 먼저 적용하고, 일치하는 규칙이 없을 때만 제한된 규칙형 분석을 사용한다.
- full POS runtime resource는 검증된 정렬 lookup index로 보존한다. CLI, Rust library와 WASM
  binding은 초기화할 때 전체 entry를 일반 분석 map이나 entry별 소유 문자열로 전개하지 않는다.
  Front-compressed 표제어는 하나의 재사용 문자열 scratch에서 복원·검증한 뒤 packed lemma
  bytes와 offset·품사 index로 보존하고, query atom의 표제어를 조회할 때 일치하는 품사
  후보만 `Analysis`로 만든다. 진단 API가 전체 entry를 명시적으로 요청할 때만 소유 entry
  view를 지연 생성한다. 새 suffix의 UTF-8을 검증한 뒤 이미 검증된 prefix에 붙여 전체
  표제어의 UTF-8을 보장한다. ASCII와 완성형 한글 음절만 있는 표제어는 그 구성으로 NFC를
  증명하고 그 밖의 표제어는 일반 NFC 검사를 수행한다. 엄격한 정렬 순서, entry 수와 누적
  decoded byte 상한 검증도 유지한다. Encoded full POS resource는 128 MiB를 초과할 수 없으며,
  decoder는 entry 저장 공간을 예약하기 전에 이 상한을 검사한다.
- 지연 조회에서도 기존 우선순위를 보존한다. core와 enriched 용언은 같은 표제어·coarse 품사의
  full POS 용언을 억제한다. 검색용 VV는 본동사끼리 우선순위를 적용한다.
  예를 들어 내장 사전의 `아니하다`는 VX만 있고 full POS에는 독립 VV도 있다.
  MeCab의 어간 행과 `Inflect.csv`의 앞 8개 필드가 같으면 복원 어간과 세부 품사를
  사전의 활용 정보와 대조한다. 다른 어간의 활용으로 확인된 행은 독립 표제어에서 제외한다.
  `진 밥`의 `진`은 `질다`의 활용이다. `만들어진`의 `진`은 피동 구성의 일부다.
  내장 보조 형용사 표지는 같은 coarse 품사의 full POS 분석보다 우선한다.
  동일한 분석은 중복하지 않는다. user lexicon의 append는 full POS
  후보를 보존하며 `replace = true`는 해당 morphology category의 core, enriched와 full POS
  후보를 모두 대체한다.
  보조 동사의 결합 문형이 별도로 확인된 경우에는 같은 표제어의 본동사가 있어도
  full POS의 VX 출처를 함께 보존한다. 본동사와 보조 동사는 같은 활용을 공유해도
  앞말에 요구하는 연결형이 다르다. 사용자 사전의 대체 설정을 우선한다.
- 명시한 coarse 품사와 일치하는 사전 분석이 없으면 해당 coarse 품사가 지원하는 세부 품사를
  모두 fallback 분석으로 만든다. `noun`은 보통명사·고유명사·의존명사를 보존하며 하나의
  보통명사 분석으로 축소하지 않는다. 같은 anchor·verifier를 만드는 분석은 branch를 합치되
  세부 품사 provenance는 모두 유지한다.
- 명시한 coarse `noun`에 full POS 사전 분석이 있으면 그 분석과 누락된 보통명사·고유명사·
  의존명사 fallback을 합집합으로 보존한다. full POS의 단일 세부 품사가 명시적 coarse 품사의
  다른 component 근거를 억제하지 않으며, user lexicon의 `replace = true`는 이 합집합보다
  우선한다.
- 일반 질의는 내장·확장·full POS·사용자 사전에서 보조 동사와 보조 형용사(VX)를
  활용 전개 전에 제외한다. 원천 사전 조회와 후행 문법 검증에는 VX를 보존한다.
  단일 질의 `aux:`는 사전 조회에서 VX만 선택해 보조 용언의 독립 활용 후보를 만든다.
  이때 내장 본동사와 full POS 보조 동사는 서로 다른 품사로 취급한다. 보조 동사 달다의
  명령형은 한국어기초사전 62361의 달라와 다오를 사용한다.
  VX만 등재되면 자동 질의는 입력 문자열을 그대로 찾고 명시한 용언 품사는 일치하지 않는다.
  미등록어에는 생산적 접미사와 명시 품사의 규칙 활용을 적용한다.
- core lexicon은 전체 표제어 목록이 아니라 불규칙 활용, 품사 중의성, 기능어, 표면형 override를 담는 예외 계층이다. embedded workflow의 검증된 주요 불규칙은 core에 유지한다. 자동 승격 기준을
  충족하지 못한 review 항목은 표준국어대사전과 우리말샘의 고정 snapshot이 같은 진단형을
  지지하고 독립 fixture가 활용과 오활용을 함께 검증한 뒤 수동 core 예외로 둔다.
  같은 동형어 안에서 진단형이 충돌하면 보류하고 동형 번호가 분리된 규칙형과 불규칙형은
  양쪽을 보존한다. 헛짓다는 우리말샘 739546이
  헛-짓다의 경계와 모음·자음 앞 활용 및 관형형 용례를 명시하며, 후행 짓다의 표준국어대사전
  진단형과 일치한다. 공개 사전에서 일괄 승격한 활용 metadata는 별도 enriched 계층으로
  관리하며, core entry 수를 corpus recall에 맞춰 무제한 늘리지 않는다.
- core lexicon의 `DropH` 형용사는 검증된 ㅎ 불규칙 표제어를 명시한다. `어떻다`, `이렇다`,
  `커다랗다`는 각각 `어떤`, `이런`, `커다란` 관형형을 만들고 규칙형 `어떻은`, `이렇은`,
  `커다랗은`은 만들지 않는다.
- full POS 산출물은 전체 entry 수, 고유 표제어 수, 품사별 entry 수를 기계 판독 가능한 통계 파일로 포함한다. source를 추가하거나 갱신할 때는 이 통계와 충돌·제외 건수의 변화를 검토한다.
- 공개 사전은 고정된 전체 내려받기 snapshot만 릴리스 입력으로 사용한다. 원본 URL·버전 또는 생성 일자·SHA-256·라이선스·추출 필드·추출기 버전을 기록하며, 인증키가 필요한 live API 응답은 릴리스 빌드 입력이나 런타임 의존성으로 사용하지 않는다.
- 여러 source의 표제어·품사 후보는 합집합으로 보존하되, 같은 표제어에 core 용언 분석이 있으면 core의 활용 metadata를 우선한다. source 간 품사 충돌과 활용 분류 미확정 항목은 산출물 통계로 보고하고 임의로 한쪽을 삭제하지 않는다.
- 배포 데이터에는 원본 버전, 출처, 라이선스, 추출 명령과 체크섬을 기록한다.
- 국립국어원 사전에서 추출·정규화·선별한 enriched 용언, 현대 어미·조사와 명사 결합 접사
  catalog는 CC BY-SA 2.0 대한민국 라이선스를 적용한다. 이 데이터가 source, native
  binary 또는 WebAssembly에 포함돼 배포되는 경우 국립국어원과 한국어기초사전·
  표준국어대사전·우리말샘을 표시하고, 라이선스 링크·가공 내용·적용 파일을 함께 고지한다.
  독립적으로 작성한 source code의 MIT License와 데이터 라이선스의 적용 범위를 구분한다.
- 저장소, npm package, GitHub release source, Homebrew 설치 문서와 site의 라이선스
  페이지는 같은 국립국어원 유래 데이터 고지를 제공한다. Site footer는 코드 전용 MIT
  문서가 아니라 코드와 데이터의 통합 라이선스 페이지를 가리킨다.
- auto 품사 coverage 기준은 300개 이상의 프로젝트 gold case마다 명시된 기대 품사 분석을 포함하는 것이다. 품사별 형태 match와 no-match는 fixture 품사를 강제해 해당 분석의 허용·금지 형태를 검증하고, 품사를 생략한 제품 동작은 [0.6절](matching.md)의 사람용 fixture와 persona profile로 분리한다. 핵심 불규칙 fixture는 core lexicon만으로도 100% 통과해야 한다.
- full POS lexicon이 없으면 core lexicon으로 계속 실행하되, `--explain query`와 명시적 사전 진단 요청에서 `preview (core lexicon only)` 상태와 자동 탐색한 모든 후보 경로를 우선순위대로 출력한다. 로드했을 때는 `loaded`와 선택된 경로를 출력한다.
- `--explain query`는 계획 전체의 Unicode 정규화 모드와 atom별 program 수, structural
  program 수와 consumption state 수를 출력한다. consumption state 수는 해당 atom의
  program들이 참조하는 서로 다른 조사·어미 소비 구성의 수다.

## 16. 데이터 사양

### 16.1 저장소 구조

```text
data/
  lexicon/
    predicates.tsv
    nominals.tsv
    modifiers.tsv
    particles.tsv
  enriched/
    predicates.tsv
    MANIFEST.toml
    NOTICE.md
  rules/
    endings.toml
    alternations.toml
    contractions.toml
    derivations.toml
  fixtures/
    morphology_cases.tsv
  generated/
    lexicon.bin
    rules.bin
```

### 16.2 용언 사전

자동 질의용 보완 표는 `crates/kfind-query/src/lexicons.rs`의 `embedded_predicate`에서
관리한다. 형용사 `없다`의 현재 관형형은 `없는`으로 한정하고 동사 `뽑다`, `쏟다`,
`씹다`, `씻다`는 규칙 활용을 사용한다. 이 표는 core 조회와 사용자 사전 병합에 참여하지
않는다. 갱신 시 고정 사전의 진단형과 출처별 활용 누락을
[`predicate_coverage.py`](../tools/morph-compare/natural/predicate_coverage.py)로
대조하고 경쟁 분석, 별도 원문 회수, 혼동 사례와 배포 비용을 검토한다.

core 용언 TSV의 열과 예시는 다음과 같다.

```tsv
lemma	pos	alternation	flags
걷다	VV	DToL
걷다	VV	Regular
듣다	VV	DToL
묻다	VV	DToL
묻다	VV	Regular
믿다	VV	Regular
돕다	VV	BToWa
눕다	VV	BToWo
짓다	VV	DropS
벗다	VV	Regular
파랗다	VA	DropH
좋다	VA	Regular
빠르다	VA	ReuDoubleL
푸르다	VA	Reo
쓰다	VV	Regular	EU_DROP
하다	VV	Ha
이다	VCP	Copula
```

### 16.3 빌드 산출물

`scripts/build-predicate-frames.sh ARCHIVE [OUTPUT]`은 고정
한국어기초사전 XML ZIP에서 용언 문형을 생성한다. 출력에는 독립
`krdict.kfpf`, 원천과 산출물의 SHA-256, 레코드 및 표제어·품사 조회 키
통계를 담은 `MANIFEST.json`, 국립국어원 출처와 CC BY-SA 2.0 KR을
명시한 `NOTICE.md`가 들어간다.
저장소의 `data/frames/krdict.kfpf`는 같은 생성 명령으로 만든 고정
산출물이다. 배포 검증은 이 파일과 `data/generated/predicate-frames.sha256`을
사용해 원천 ZIP 없이 재현할 수 있다.

호환 엔진은 `KFPF1`과 manifest에 기록한 원천 SHA-256을 지원하는
Contextual 빌드다. 디코더는 형식, 원천, 본문 체크섬과 레코드를 검사하고
항목별로 오류를 반환한다. 문형 자원은 호출자가 bytes로 공급하며, 문형을
사용하지 않는 통사 검색에서도 같은 Contextual 엔진을 쓸 수 있다.

개발용 TSV·TOML을 빌드 스크립트에서 검증하고 compact binary로 변환한다.

검증 항목:

- 중복 항목은 허용하되 완전히 같은 행은 경고
- 존재하지 않는 rule id 거부
- NFC가 아닌 표제어 거부 또는 자동 정규화 후 경고
- 용언 표제어의 기본형 형식 검증
- override 충돌 검증
- fixture에서 모든 사전 class가 최소 한 번 사용되는지 확인

enriched 용언 데이터는 core 용언 schema에 선택적 `derivations` 열을 더해 별도 파일과 라이선스로
관리한다. 각 항목은 `rule.id=target-lemma` 형식이며 core 용언 데이터에는 이 열을 요구하지 않는다.
동일한 `lemma`, `pos`, `alternation`, `flags`, `overrides`, `derivations`가 core에 있으면 core만 보존하고,
alternation이 다르면 같은 세부 품사라도 모두 보존한다. full POS의 규칙형 fallback은 core와
enriched를 합친 결과에 같은 coarse 품사가 없을 때만 추가한다.

내장 데이터는 `include_bytes!`로 실행 파일에 포함해도 된다. 이 데이터는 프로젝트가 직접 관리하고 라이선스를 명확히 할 수 있어야 한다. 사용자가 교체할 사전은 외부 파일로 추가 로딩한다.
Agent skill은 source tree의 `skills/kfind/SKILL.md`를 유일한 원본으로 삼는다. CLI fallback
문자열과 distribution asset은 이 파일에서 생성하며 내용이 서로 달라지지 않아야 한다.

### 16.4 사용자 사전

기본 위치:

```text
$XDG_CONFIG_HOME/kfind/lexicon.toml
$HOME/.config/kfind/lexicon.toml
```

예:

```toml
[[predicate]]
lemma = "플러그인하다"
pos = "verb"
alternation = "Ha"

[[nominal]]
surface = "LLM"
```

사용자 사전은 내장 사전에 추가된다. 동일 lemma의 분석을 덮어쓰려면 `replace = true`를 명시한다.

### 16.5 사전 bootstrap 전략

런타임 분석기를 쓰지 않더라도 `auto` 품사 판별에는 폭넓은 표제어 데이터가 필요하다. 다음 자료는 런타임 엔진이 아니라 릴리스 데이터 생성 단계에서만 평가한다.

- `mecab-ko-dic`: 표제어·품사 후보의 bootstrap 자료. MeCab이나 Lindera의 문장 분석 알고리즘은 사용하지 않는다. 독립 어휘 행의 headword와 품사만 추출·정규화·중복 제거하며, `Inflect`·`Preanalysis`와 문맥용 지정사 표면형은 제외한다. 상세 활용 정보는 core 사전과 gold corpus로 관리한다.
  원천의 품사와 표준 사전의 확인된 품사가 다른 행에는 행 단위 교정을 적용한다.
  런타임에서도 교정으로 대체된 원천 어간·품사를 이전 full POS 산출물에서 추가하지
  않으며, 다른 출처의 독립 표제어는 별도로 조회한다.
  compact component의 활용 행에서 어간 품사를 교정할 때는 전체 분석과 어간
  성분의 품사를 함께 갱신한다. 교정된 품사에 결합할 수 없는 어미의 행은 제외한다.
- KoParadigm: 용언·어미 분류와 활용 결과의 오프라인 참조 자료. Python 런타임 의존성으로 두지 않고, 규칙 설계와 differential fixture 생성에만 사용한다.
- 국립국어원 사전 자료: 라이선스와 재배포 조건을 충족하는 범위에서 품사와 활용 검증 자료로 사용한다. 전체 내려받기 snapshot은 릴리스 후보 데이터고, Open API는 snapshot 갱신 후보를 조사하는 개발 도구로만 사용한다.

정적 표제어 lookup과 corpus-side component 판정은 별도 resource와 품질 지표로 평가한다.
full POS 경로와 제품 compact component 경로는 Viterbi 분석, 비용 행렬과 미등록어 처리를
사용하지 않는다. 비용 기반 비교가 필요한 진단 도구만 별도 full morphology artifact를 읽는다.
표준국어대사전의 표기·원어·품사가 붙임 범위를 확정하고, 다른 분석의 동형 표제어가 없으며
MeCab 합성 명사 성분이 같은 위치에 정렬되면 compact component에 그 접미사 품사를 기록한다.
고유어 접두사의 자동 추출은 접사 표제어의 단어 용례와 유일한 명사 표제어의
붙임표가 일치하는 위치를 `XPN` 성분으로 기록한다.
접두사 자료와 MeCab 합성 명사 원본의 두 성분이 같은 위치에 정렬되면
MeCab 분석의 첫 품사를 `XPN`으로 교정한다. 다른 분절과 뒤 성분의
품사는 보존한다.
개별 사전·말뭉치 근거로 첫 성분의 품사가 확인된 일반 명사와 고유 명사는
원천 합성 분석과 성분열이 일치하는 행을 교정한다.
사이시옷을 포함한 합성 성분에 잘못 붙은 독립 품사 태그는 제거한다.
MeCab 구조 자료에서 `-ㄴ다/-는다`의 연결 어미·관형형 어미 태그는 종결 어미로 교정한다.
인용과 같은 뒤 결합은 종결 어미 다음의 별도 형태 경계에서 검증한다.
원문의 한 음절에 합쳐진 성분에 독립 품사를 정렬할 수 없으면 해당 범위를
미분류로 두고, 함께 정렬된 다른 성분과 전체 명사 분석을 보존한다.
원천 성분의 `-는·-던·-은·-을`이 명사형으로 표기된 경우 관형형으로 읽는다.
활용 분석에 같은 표기가 있으면 확인된 마지막 어미의 태그를 교정한다.
표준국어대사전 또는 우리말샘이 붙여쓰기를 허용한 전문 용어에서 표기와 원어로 명사
성분을 확인하면 붙여 쓴 표기에도 같은 성분 범위를 기록한다.

### 16.6 외부 사전 데이터 정책

Homebrew 패키지는 프로젝트가 작성한 core 예외 사전과 검증된 full POS lexicon을 함께 설치한다.
full POS를 로드하지 않은 `auto` 품사 판별은 preview 상태로 표시하고 명시적 품사 태그 사용을
안내한다.

우리말샘 등 외부 데이터를 활용할 경우 다음을 분리한다.

- 원본 라이선스와 출처 표시
- 예문 등 제3자 권리 가능성이 있는 필드 제외
- 소스 코드와 사전 데이터의 라이선스 구분
- 파생 데이터가 기본 바이너리에 포함되는지 별도 검토
- API 키나 네트워크 접속을 런타임 요구사항으로 만들지 않음

대규모 외부 사전은 코드와 분리된 데이터 산출물로 만든다. full POS lexicon은 최소 배포에서
제외하고 품사 태그 중심으로 동작할 수 있지만, component 판정을 제공하는 `smart` 배포는 compact
component resource를 바이너리 밖의 필수 정적 asset으로 함께 제공해야 한다.
설치 자료 중 검색에 사용할 파일은 질의 계획과 프로필로 정한다. Native CLI는
붙여 쓴 보조 용언의 범위를 확인하는 Broad 계획에서도 선택 성분 자료를 사용할 수 있다.
파일 선택과 초기화 오류는 [CLI 사양](cli.md)을 따른다.

활용 정보가 있는 source는 표제어·품사와 분리해 다음 절차로 처리한다.

1. 공개된 활용형 중 현재 alternation을 구분하는 진단형만 추출한다.
2. 하나의 alternation으로 설명되는 항목만 enriched 후보로 만든다.
3. 여러 규칙이 가능하거나 source가 충돌하면 자동 승격하지 않고 review 목록에 남긴다.
4. core fixture 또는 독립 dev case로 확인된 후보만 활용 metadata 계층에 반영한다.

자동 분류 대상은 사전 판별이 필요한 `DToL`, `DropS`, `BToWa`, `BToWo`, `DropH`,
`ReuDoubleL`, `Reo`, `UToEo`다. 같은 종성의 규칙형과 `RegularEuDrop`은 자동 승격하지 않고
분류기의 대조군으로 기록한다. 단, 같은 `(lemma, fine_pos)`에서 독립 사전 합의가 있는 불규칙형과
규칙형 source record가 각각 확인되면 불규칙형이 full POS fallback을 가리지 않도록 규칙형도
companion 분석으로 함께 보존한다. 진단형은 런타임 `generate_predicate_branches`가 해당 lexical
rule id로 생성한 anchor를 사용하며, importer에서 별도의 한글 교체 규칙을 복제하지 않는다.

자동 승격은 한국어기초사전과 표준국어대사전의 독립된 source record가 같은 `(lemma, fine_pos,
alternation, flags)`를 지지할 때만 허용한다. 우리말샘은 추가 근거와 review 자료로만 사용한다.
서로 다른 source record가 같은 `(lemma, fine_pos)`에 규칙형과 불규칙형을 각각 지지하면 두 분석을
보존한다. 하나의 source record가 둘 이상의 분류 진단형을 동시에 포함하면 자동 집계에서 제외한다.
수동 core 예외는 이 자동 승격 조건을 바꾸지 않는다. 해당 항목은 고정 snapshot의 source record id,
선택 이유와 fixture 결과를 benchmark 보고서에 남기며, core 중복으로 바뀐 상태를 생성 report와
통계에 반영한다.

core와 완전히 같은 분석 및 `derivations.toml`의 생산 접미 규칙으로 이미 생성되는 분석은 enriched
출력에서 제외하고 report에 중복 상태로 남긴다. `UToEo`처럼 독립 사전 합의가 있어도 이미 core에
있는 유형은 신규 행을 만들지 않는다. 승격 건수와 분류별 대조군·중복·review 건수는 생성 통계에
기록한다.

importer의 원시 레코드 grain은 `(source, source_id, raw_homonym, lemma, fine_pos)`다. 동형어
식별자를 제거한 `(lemma, fine_pos)`는 집계 키로만 사용하며, 서로 다른 source record에서
확인된 복수 alternation은 충돌로 간주하지 않고 합집합으로 보존한다. redirect, 비표준어,
방언과 옛말은 자동 승격하지 않는다.

구조화된 사전 표면형은 기존 enriched predicate TSV 안의 `SurfaceOnly` 분석으로 저장한다.
별도 전체 활용형 사전이나 런타임 문장 분석기는 추가하지 않는다. `SurfaceOnly`는 같은 품사의
core·enriched 분석이나 full POS fallback을 가리지 않으며, 기본형과 사전에 기록된 정확한
표면형만 만든다. 이 분석의 기본형은 거기서 끝나며 구조 어간, 인용형과
`-건대` 결합은 독립된 활용 분석에서 생성한다. provenance-only rule id `lexical.dictionary-conjugation`,
`lexical.dictionary-adverbial-i`, `lexical.dictionary-related-adverb`는 rule registry의 생산
규칙이 아니며 이 분석에서만 허용한다.

사전 피·사동 파생 관계도 같은 enriched TSV의 `SurfaceOnly` 분석에
`voice=target-lemma`로 저장한다. `SurfaceOnly`의 파생 열에서만 `voice`를
`lexical.dictionary-voice`로 읽는다. 전체 규칙 이름으로 기록한 사전도 같은 분석 출처를 갖는다.
이 행은 base의 full POS 분석을 가리지 않고
target 동사의 일반 활용기를 재사용한다. 한국어기초사전의 동사·형용사가 동사를
`파생어`로 직접 가리키고 역참조 ID와 표기가 일치해야 한다. 이·히·리·기·우·구·추
접사와 어간 교체형은 생성기의 형태 대조를 거친다. 받침 없는 마지막 음절의 ㅏ가
ㅐ로 바뀌는 직접 파생은 초성과 앞부분이 모두 같아야 한다. 합성 용언도 전체 표제어
쌍에 대한 양방향 참조를 확인한다. 이 대조로 확인할 수 없는 어간 교체는
표준국어대사전의 의미별 피동사·사동사 표기와 대조한
`tools/nikl-lexicon/reviewed-voice.tsv`의 양쪽 ID와 표제어로 확인한다.
같은 양방향 링크 검사를 적용하고 표준국어대사전에도 양쪽이
해당 품사의 일반어로 있을 때만 자동 승격한다.
ㄷ·ㅂ 불규칙 용언과 르 불규칙 동사, ㄹ 탈락 동사와 받침이 있는 규칙 합성 동사의 경우 표준국어대사전과 우리말샘에서 원형과 결과 동사의 일반어
뜻 번호, 표기, 품사와 피·사동 방향이 모두 일치하는 정형 참조를 빌드 시 대조한다.
ㄷ은 같은 원뜻에 연결된 활용에서 원형을 보존한 `-는`과 ㄹ로 교체된 `-으니`,
`-아/어`를 모두 확인하고 교체 어간에 `리다`가 이어지는 결과만 허용한다.
ㅂ 형용사는 ㅂ을 뺀 형태의 `-워·-우니`를 모두 확인하고 원래 어간에 `히다`가
붙는 사동만 허용한다. ㅂ 동사는 `-워·-우니`와 원형의 `-는`을 확인한다. 한 음절 어근의
사동에 원래 어간과 `히다` 또는 ㅂ을 뺀 어간과 `이다`가 결합하고, 같은 앞부분을
덧붙인 두 동사가 같은 활용 교체와 사동 관계를 보일 때 합성어의 관계를 생성한다.
받침이 있는 규칙 동사는 어간을 유지한 `-는·-으니`와 모음에 맞는 `-아/어`를 확인한다.
어간 뒤에 `이다`가 붙는 관계를 대조하며 두 사전에서 `히다` 결합이 확인된
ㄱ·ㄵ·ㄷ·ㄺ·ㄼ·ㅂ·ㅈ 받침에서는 `히다`도 대조한다.
ㄴ·ㄷ·ㄻ·ㅁ·ㅅ·ㅈ·ㅊ·ㅌ 받침에서는 `기다`도 대조한다.
겹치는 받침은 후보를 각각 검사하고 원뜻과 결과뜻이 직접 연결된 결합만 채택한다.
한 음절 어근과 전체 동사가 모두 같은 규칙 활용과 접미사 결합을 보이고 양쪽 피동 또는
사동 방향이 같아야 한다. 합성어 자체의 뜻별 참조가 있는 조합에 한한다.
르 불규칙 동사는 뒤쪽에 같은 표기가 있는 동사와 전체 동사에서 각각 `-르니`와 앞 음절에 ㄹ을
더한 `-ㄹ라/ㄹ러`를 확인한다. 두 동사가 같은 방식으로 교체된 어간에 `리다`를 붙여
둘 다 피동이거나 둘 다 사동이고 전체 동사의 앞부분이 유지되어야 한다. 이 대조는 활용 유형을 확인하며
어근 경계를 확정하지 않는다. 준말은 양쪽 본말과 준말의 상호 참조, 본말의 직접 관계와
준말의 문형을 개별 검토한다.
ㄹ 탈락 동사는 모음에 맞는 `-아/어` 앞에서 ㄹ을 유지하고 `-니·-오` 앞에서 모두
탈락할 때 원래 어간에 `이다`가 붙은 사동과 `리다`가 붙은 피동·사동을 대조한다.
전체 동사에 대한 직접 지시가 필요하다. 같은 원뜻에서 두 방향이 확인되면 각각의 결과 뜻을 보존한다.
받침 없는 어간의 ㅏ·ㅓ·ㅡ가 ㅐ·ㅔ·ㅢ로 바뀌고 `-우-`가 붙는 사동은
원형의 `-니`와 `-아/어` 결합형, 결과의 `-우어·-워·-우니`를 확인한다.
합성 동사는 두 사전의 원뜻·결과뜻 번호까지 일치해야 한다. 한 음절 어근은
두 사전의 사동 지시에서 원뜻 번호가 같고 결과 뜻 번호만 다르면 기초사전의
양방향 참조가 있을 때 어근의 교체를 확인하는 데만 쓴다.
받침 없는 ㅗ 어간은 `-아` 결합형과 ㅘ 축약형, `-니` 결합형을 확인하고
`이다`가 붙은 피동과 사동을 각각 대조한다. 두 사전의 직접 지시가 한 음절 어근과
전체 동사에서 같은 방향이어야 한다. 원형의 축약과 결과 동사의 준말은 별도로 확인한다.
받침 없는 ㅣ 어간은 `-어` 결합형과 ㅕ 축약형, `-니` 결합형을 확인한다.
`이다` 피동과 `우다` 사동의 뜻 번호와 방향을 각각 확인한다. 두 음절 이상인 어간은
끝 음절과 같은 단음절 어간의 결합 방향도 확인한다. 이 대조는 활용과 접미사 선택에만
쓰며 합성어의 어근 경계를 결정하지 않는다. 한 표제어가 다른 동사의 파생 결과이면서
또 다른 파생의 원형일 수 있으므로 두 역할을 따로 확인한다.
받침 없는 ㅡ 동사에서 `-아/어` 앞의 ㅡ 탈락과 `-니` 앞의 유지를 확인한다.
원래 어간에 `이다`가 붙은 피동과 ㅢ로 바뀐 어간에 `우다`가 붙은 사동을 따로 대조한다.
두 사전에서 피동 풀이가 원뜻을 반복하면 개별 검토한다.
받침 없는 ㅟ 어간은 `-어`와 `-니` 결합을 확인한다. 두 사전에서 전체어의
원뜻·결과뜻 번호와 방향이 일치하는 `이다` 피동·사동과 `우다` 사동을 연결한다.
동일한 표기의 피동과 사동은 원형과 결과의 뜻 번호별로 보존한다.
ㅈ 받침 용언의 `-추-` 사동은 어간을 유지한 `-아/어`, `-으니`와 동사의 `-는`을 확인한다.
결과 동사의 `추어·춰·추니`와 두 사전의 전체어 사동 지시가 원형 품사와 뜻별로 일치해야 한다.
양쪽에서 원뜻만 반복하는 풀이는 개별 검토한다.
규칙 합성 동사의 `-히-` 사동에서 표준국어대사전이 뜻 대신 단어를 지시하면
우리말샘이 지시한 원뜻이 그 표준 단어에 속하는지 확인한다. 결과 뜻 번호, 표기와 방향이
모두 일치하고 한 음절 어근에도 같은 사동이 있을 때만 해당 뜻을 연결한다.
규칙 동사와 ㄹ 탈락·르 불규칙 동사, 모음 교체 사동과 ㅗ·ㅣ·ㅟ 어간의 결과 풀이가 두 사전 모두에서 원뜻을 그대로 반복하면 논항 변화를 개별 검토한다.
별도 검토 목록 `tools/nikl-lexicon/reviewed-voice-senses.tsv`에는 표준국어대사전의
양쪽 표제어 ID와 우리말샘의 뜻별 대응을 기록한다. 양쪽 사전에서 지정한 ID와
일반어 표제어·품사가 일치할 때 해당 방향의 직접 관계를 추가한다. 같은 표제어 쌍의
여러 뜻은 근거별로 보존하고 검색에는 한 관계로 제공한다.
결과 동사 자체를 질의할 때 독립 동사
분석이 없으면 해당 표제어의 규칙 활용을 사용한다. 사용자 교체를 우선한다. Source record와
target record ID를 report에 보존하고 검색 시 정의·예문 문자열은 사용하지 않는다. `smart`는 생성된 target
활용 표면 전체가 source의 완성된 용언+어미 구조와 일치할 때만 승인한다. 관계가 없는 동사에
voice 접미사를 추측하거나 target 표면을 base의 단순 alias로 취급하지 않는다. 구조화 필드가
피동과 사동 의미 역할을 구분하지 않으므로 정의·예문을 읽어 둘 중 하나로 임의 분류하지 않는다.

사전 활용형은 한국어기초사전과 표준국어대사전의 `일반어` record가 같은
`(lemma, fine_pos, surface)`를 지지할 때만 후보로 삼는다. core, 자동 승격된 alternation과
품사가 확인된 `하다`, `스럽다`, `답다`, `롭다`의 생산 규칙으로 이미 생성되는 surface는
중복 저장하지 않는다. 단, 형용사의 현재 관형형 ‘-는’과 `BToWa`에서 ‘우’와 구별되는
‘-오니’는 두 사전의 활용 근거를 보존한다. 이들을 포함한 잔여 surface는 `lexical.dictionary-conjugation`으로 기록하며
`inflection`과 `derivation`에서 사용할 수 있다.

형용사 `-이` 부사형은 importer가 `-없다`, `-같다` 계열의 `어간 + 이`, `르 → ㄹ리`,
ㅂ 불규칙 활용이 확인된 어간에서 끝 ㅂ을 뺀 뒤 `-이`가 붙는 후보를 계산한다.
활용형이 비어 있는 record는 같은 표제어의 다른 한국어기초사전·표준국어대사전 record에서
확인된 활용을 참고한다.
한국어기초사전과 표준국어대사전의 `일반어` record가 각각 원형을 형용사로, 같은 후보 표면을
부사로 독립 등재한 경우에만 `lexical.dictionary-adverbial-i`로 승격한다. 이 표면형은
`inflection`과 `derivation`에서 사용할 수 있다. 원형·결과 표제어의 source record ID를 함께
보존하며, 사전에서 확인되지 않은 후보와 자유 텍스트에서 추출한 형태는 저장하지 않는다.
`smart`는 이 표면형의 양쪽 token 경계와 전체 `MAG` 구조 근거를 요구하며 다른 어휘나 조사에
붙은 내부 span으로 확장하지 않는다.
같은 `(lemma, fine_pos, surface)`가 아래의 양방향 관계에도 포함되면 두 사전 합의를 우선해
`lexical.dictionary-adverbial-i` 하나로 기록한다.

한국어기초사전 `RelatedForm`은 source가 동사·형용사이고 target이 부사이며, 양쪽 entry가 서로의
ID를 가리키고 각 `writtenForm`이 참조한 entry의 표제어와 일치하는 `파생어` 관계만 사용한다.
이 surface는 `lexical.dictionary-related-adverb`로 기록하고 `--derived`에서만 연다.
예문과 정의에서 문자열을 추출하지 않는다.

분류 생성기는 한도와 무관하게 candidate, report와 통계를 한 번 생성한다. 별도 validator가
surface-only 행 수를 보고하고 배포 `predicates.tsv`의 64 KiB 한도를 판정한다. 행 수는 UTF-8 길이가
다른 활용형·관계형의 실제 parse·배포 비용을 대표하지 않으므로 hard limit으로 쓰지 않는다.
검증에 실패하면 candidate 디렉터리를 보존해 생성 없이 validator를 다시 실행할 수 있어야 한다.
Source snapshot 갱신으로 byte 한도를 넘으면 중복 생성 규칙과 분류 누락을 먼저 해소하고, 한도 변경은
별도 성능·배포 크기 검토로 결정한다. report에는 생략된 생성형, 배포 surface-only 활용형·파생형,
source record ID와 artifact byte 수를 구분해 기록한다.

한국어기초사전 snapshot을 XML로 읽기 전에 XML 1.0에서 허용하지 않는 바이트를 검사한다.
고정 snapshot에서 사전에 기록한 값과 위치만 제거할 수 있으며, 종류·개수·위치가 달라지면
생성을 실패시킨다. manifest에는 원본 파일명·생성일·SHA-256, 정제 내역, source별 입력·후보·
충돌·제외 건수와 생성기 version을 기록한다.
검증된 ZIP의 XML은 `${XDG_CACHE_HOME:-~/.cache}/kfind/nikl/<source>/<sha256>`에 한 번만
추출하고 이후 생성에서 재사용한다. `KFIND_NIKL_CACHE`로 cache root를 바꿀 수 있으며,
SHA-256이 달라지면 별도 디렉터리에 다시 추출한다.

사전 의존도는 품사 추측을 넓혀 낮추지 않는다. `하다`, `되다`, `시키다`, `스럽다`,
`답다`, `롭다`처럼 경계가 명확한 생산 접미 규칙과 어미 continuation을 우선 보강한다.
미등록 `다` 종결어 전체를 용언으로 추측하는 fallback은 추가하지 않는다.
