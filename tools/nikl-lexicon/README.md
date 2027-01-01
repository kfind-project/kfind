# 국립국어원 용언 사전 importer

## 합성 동사 관계 전수 검토

[판정 기준](../morph-compare/predicates/audit1335/policy.md)에 따라 표준사전 경계와 네 활용을 만족한 관계를 검토한다.
아래 명령의 R은 compound-audit/run1, G는 generalization의 기존 실행 디렉터리다.
OUT은 별도 작업 경로, CORPUS는 ko_gsd-ud-train.conllu다. 동결 시점의 사전 해시를 대조한다.

```sh
t=tools/nikl-lexicon
mkdir -p "$OUT/independent"
python3 "$t/compound_population.py" "$R" "$G" "$OUT"
python3 "$t/compound_cards.py" fresh "$R" "$CORPUS" "$OUT/independent"
for group in dev sealed missing; do python3 "$t/compound_cards.py" "$group" "$R" "$G" "$OUT"; done
python3 "$t/compound_policy.py" "$G" "$OUT"
python3 "$t/compound_recheck.py" "$OUT"
python3 "$t/compound_ledger.py" "$OUT" "$OUT"
python3 "$t/compound_score.py" "$OUT" "$OUT"
```

카드 폴더에는 다른 판정 결과를 섞지 않는다. 고정 표본의 재현에는 저장소의 population.tsv 및 자체 검토표를 사용한다.
새 자료는 split.json과 review.tsv의 출처·키·판정 변화를 확인한 뒤 분리해서 검토한다.
카드는 검색 결과와 예측을 제외하며 각 파일은 최대 50행이다.
원표제어·동형 ID와 활용은 evidence.tsv, 완성형은 forms/complete.tsv에서 추적한다.

고정한 국립국어원 사전 snapshot에서 검토된 `DToL`, `DropS`, `BToWa`, `BToWo`,
`DropH`, `ReuDoubleL`, `Reo`, `UToEo` 용언 계층을 생성합니다. 같은 모양의 규칙
활용과 규칙 `EU_DROP`은 control로 보존합니다. 동일 표제어·세부 품사에서 독립된
record가 불규칙 분석과 규칙 분석을 함께 지지하는 경우에만 규칙 분석을 냅니다.

Python adapter는 세 ZIP snapshot을 읽고 source record와 동형이의 identity를 보존한
정규화 용언 record를 만듭니다. 형용사에서 부사로의 후보는 `-없다`·`-같다`와 `이`,
`르`와 `ㄹ리`, ㅂ 받침이 탈락한 어간과 `이`를 대조합니다. 한국어기초사전과
표준국어대사전이 형용사와 결과 부사를 모두 독립적으로 등재한 경우에만
활용 검색에 기록합니다.

기초사전의 파생어 표기는 있고 결과 ID가 비었거나 0이면 형용사의 활용에서
계산한 부사형과 대조합니다. 표준국어대사전의 부표제어 번호가 같은 일반어
부사를 지시하고 우리말샘에도 같은 형용사와 부사가 등재된 경우 파생 검색에
추가합니다. REPORT의 원형과 결과 번호는 표제어의 근거를 표시합니다.
복수의 뜻 번호는 각 쪽의 등재 목록입니다.
기초사전의 형용사에 파생어 표기 자체가 없을 때는 세 사전에서
`-아/-어`와 `-으니` 활용이 모두 일치하는지 확인합니다. 이 경우에도
표준 부표제어 번호·표기와 우리말샘의 부사 등재를 확인한 뒤 파생 검색에 추가합니다.

한국어기초사전의 양방향 파생 관계에서 동사·형용사와 결과 동사 사이의
이·히·리·기·우·구·추 결합과 어간 교체형을 확인합니다. 받침 없는 어간 끝의 ㅏ→ㅐ 교체는
초성과 앞부분을 유지합니다. 예를 들어 나다→내다와 끝나다→끝내다는 각각 표제어 전체의 파생어 ID·표기와 역참조가 필요합니다.
Rust classifier는 kfind 용언 generator로 진단 활용을
만들고 두 사전의 합의를 확인합니다. 우리말샘은 audit evidence로 보존합니다. Core
중복과 생산적 접사 규칙으로 만들 수 있는 분석은 report에만 기록하고 배포
artifact에서는 제외합니다. 기초와 표준이 모두 동사와 형용사로 등재한 일반어
`-하다` 표제어는 두 품사의 분석을 함께 유지합니다. 자동 질의의 생산적 동사 규칙은
사전 분석이 없을 때 적용되므로 형용사를 보강할 때 동사도 함께 기록합니다.
core가 이미 제공하는 분석은 제외합니다.
기초와 표준이 확인한 형용사의 현재 관형형 `-는`은 배포 사전에 보존합니다.
표준의 같은 단어 번호에 동사와 형용사의 활용이 함께 제시되고 두 품사 모두
기초와 표준에 같은 어간의 `-는`이 있으면 우리말샘의 품사별 활용을 대조합니다.
양쪽 품사에 활용이 실리고 동사에만 해당 관형형이 있으면 동사에 귀속합니다.
`있다`·`없다` 계열과 `계시다`는 이 구별에서 제외합니다.
표준국어대사전에서 일반 명사 표제어의 분절과 단일 어간의 어원이 함께
명사 파생을 명시하면 같은 사전의 일반어 용언 표제어와 연결합니다.
분류 보고서에 용언과 명사의 원천 ID를 함께 기록합니다.
배포 TSV의 `S`는 `SurfaceOnly`입니다. 파생 열에는 `v=결과어`를 씁니다.
활용 유형이 `Ha`이고 추가 속성이 없는 연속 동사·형용사 쌍은
`VV+VA` 행의 첫 열에 어기를 세미콜론으로 구분해 저장합니다.
REPORT.tsv는 각 품사별 원천 번호를 유지합니다.
사전을 읽을 때 분석 출처를 `lexical.dictionary-voice`로 복원합니다.
표면형 열에는 활용형 `c`, 부사형 `i`, 관련 부사 `a`, 관련 명사 `n` 중 하나와
`=표면형`을 씁니다. [규칙 이름](../../specs/resources.md)은 읽을 때 복원합니다. 단축 이름을 지원하는 엔진과 그에 맞는
배포 TSV를 함께 사용합니다.

정규화 단계에서 `records.tsv` 옆에 `voice-senses.tsv`를 생성합니다. ㄷ이 ㄹ로
바뀌는 원형의 세 활용과 교체 어간에 `리다`가 붙은 결과를 대조합니다.
ㅂ 불규칙 형용사는 `-워·-우니` 활용과 ㅂ을 유지한 `히다` 사동을 대조합니다.
ㅂ 불규칙 합성 동사는 원형과 후행 어근의 `-는·-워·-우니` 활용을 확인하고
같은 앞부분을 유지하는 사동 관계를 양쪽에서 확인합니다.
규칙 활용하는 유받침 동사는 어근과 전체어의 `-는·-으니·-아/어`를 확인합니다.
어근과 전체어에서 `이다` 결합과 피·사동 방향이 같아야 합니다. ㄱ·ㄵ·ㄷ·ㄺ·ㄼ·ㅂ·ㅈ 받침은
`히다`도 같은 방식으로 대조합니다. 한 음절 규칙 동사 자체도 두 사전의 원뜻과 결과뜻,
사동 지시가 일치하면 `히다` 사동을 생성합니다. 르 불규칙 동사는 `-르니`와 `-ㄹ라/ㄹ러`의
교체가 뒤쪽 동사와 전체어에서 모두 확인되고 두 동사에 같은 방향의 `-ㄹ리다` 피동 또는 사동
지시가 있어야 합니다. 뒤쪽 표기가 같다는 사실만으로 어원이나 분절을 결정하지 않습니다.
표준국어대사전과 우리말샘에서 전체 단어의 원뜻 번호, 표기, 품사와 방향을 대조합니다.
한 음절 규칙 동사에서 받침 뒤의 `이다`와 ㄴ·ㄷ·ㄻ·ㅁ·ㅅ·ㅈ·ㅊ·ㅌ 뒤의 `기다`는
두 사전에서 일치하는 피동과 사동 뜻끼리 연결합니다.
한 음절 ㅁ 받침 동사의 활용표에 ‘-는’이 없으면 두 사전에서 ‘-아/어’와 ‘-으니’
앞의 ㅁ 유지와 같은 뜻의 ‘-기-’ 피동 지시를 확인합니다. 해당 단어의 피동에만 씁니다.
우리말샘에서 원뜻 번호와 표제어 외에 `「1」`처럼 순서까지 지정하면 원뜻의 `group_order`도 확인합니다.
결과 뜻 번호가 달라도 같은 원뜻을 직접 지정한 같은 활용 유형의 결과가 판본별로 하나이고,
두 원형 풀이와 두 결과 풀이가 각각 일치하면 연결합니다. 지시문을 제외한 풀이에서 공백
간격만 정규화합니다. 빈 풀이와 원뜻을 반복한 풀이는 이 대조에서 제외합니다.
ㄹ 탈락 동사는 `-아/어` 앞에서 ㄹ을 유지하고 `-니·-오` 앞에서 ㄹ이 빠질 때
어간에 `이다`가 붙은 사동과 `리다`가 붙은 피동·사동을 대조합니다.
두 사전에서 전체 동사를 직접 지시한 뜻을 방향별로 확인합니다.
ㄹ이 탈락하는 형용사는 같은 세 활용을 확인해 `리다` 사동을 대조합니다.
ㅀ 받침 동사는 어간이 유지되는 `-는·-으니·-아/어`를 확인한 뒤 한 음절 어근의
`리다` 피동·사동과 합성어의 뜻별 지시 방향을 비교합니다.
받침 없는 어간의 ㅏ·ㅓ·ㅡ가 ㅐ·ㅔ·ㅢ로 바뀌는 `-우-` 사동은
원형의 `-아/어·-니`와 결과의 `-우어·-워·-우니`가 확인되고 한 음절 어근과
합성 동사에 각각 사동 참조가 있을 때 생성합니다.
받침 없는 ㅗ 어간은 `-아`와 그 축약형 ㅘ, `-니`를 모두 확인합니다.
한 음절 어근과 전체 동사에서 `이다`가 붙는 피동 또는 사동 지시가 같은 방향이어야 합니다.
결과 동사가 ㅚ 어간으로 줄어들면 본말과 준말의 양방향 참조를 두 사전에서
뜻별로 대조하고 준말의 ‘뵈어·봬·뵈니’와 같은 활용을 확인합니다.
받침 없는 ㅜ 어간은 `-어`와 그 축약형 ㅝ, `-니`를 모두 확인합니다.
`이다` 결합형과 ㅟ로 줄어든 형태는 각각 두 사전에서 전체어의 같은 뜻을 가리키는
피동·사동 지시를 확인합니다. 본말·준말 지시만 있는 뜻은 개별 검토합니다.
받침 없는 ㅐ·ㅔ 어간은 `-어` 결합형과 어간만 남는 축약형, `-니` 결합형을 확인합니다.
받침 없는 ㅚ 어간은 `-어` 결합형과 ㅙ 축약형, `-니` 결합형을 확인합니다.
`이다` 결합형이 지시하는 원뜻과 결과 뜻, 방향을 전체어 기준으로 대조합니다.
ㅐ·ㅔ 뒤 `우다` 사동은 결과의 `우어·워·우니`와 두 사전의 사동 지시를 함께 대조합니다.
단순한 본말과 준말 또는 비표준 표기 안내는 사동 연결의 근거로 쓰지 않습니다.
규칙 받침·ㄹ 탈락·르 불규칙 동사에서 두 준말이 각각 가리키는 본말의 뜻 사이에
직접 피·사동 지시가 있으면 두 사전에서 같은 접미사와 활용 유형을 확인합니다.
본말에서 준말로 돌아오는 표준 표제어 또는 뜻 참조와 우리말샘 뜻 참조를 확인하고
우리말샘의 준말 뜻 번호와 표준 표제어 번호를 기록합니다.
받침 없는 ㅣ 어간은 `-어`와 그 축약형 ㅕ, `-니`를 확인하고 `이다` 피동과 `우다` 사동을
따로 대조합니다. 두 음절 이상인 어간은 끝 음절과 같은 단음절 어간의 결합 방향도
확인합니다. 전체어의 뜻을 판정할 때는 전체어에 대한 직접 참조를 사용합니다.
ㅡ 탈락 동사는 원래 어간의 `이다` 피동과 모음 교체를 거친 `우다` 사동을 구별합니다.
두 사전에서 파생형의 뜻과 방향이 일치하고 준말과 본말이 서로 지시할 때
ㅢ 어간의 준말도 연결합니다. 준말의 활용과 원형의 품사를 확인합니다.
동사 뜨다의 피동 뜨이다와 형용사 뜨다의 사동 띄우다는 모두 띄다로 줄 수 있습니다.
ㅏ·ㅏㅎ 어간의 피동형이 ㅐ로 줄면 본말의 뜻 번호로 원형을 구별합니다.
쌔다가 싸이다와 쌓이다를 가리키는 뜻을 각각 확인하고 흔하다는 뜻은 제외합니다.
ㅏ 어간의 합성 동사는 어근과 전체 동사에서 같은 ‘-이다’ 피동이 확인되면
전체 동사에 대한 두 사전의 직접 지시를 사용합니다.
받침 없는 ㅕ 어간은 ‘펴·펴니’와 같은 활용과 ‘-이다’ 피동 지시를 대조합니다.
ㅖ·ㅣ 준말은 두 사전에서 본말의 같은 피동 뜻과 양방향으로 연결되어야 합니다.
펴이다의 준말 폐다와 갈증을 뜻하는 켜이다의 준말 키다가 여기에 해당합니다.
받침 없는 ㅟ 어간은 `-어`와 `-니` 결합을 확인하고 `이다` 피동·사동과 `우다` 사동을
두 사전의 전체어 뜻별로 대조합니다.
규칙 합성 동사의 `-히-` 사동에서 표준의 단어 지시와 우리말샘의 뜻 지시를 연결할 때는
같은 결과 뜻 번호와 원형 표기를 대조하고 원뜻이 표준의 해당 단어에 속하는지 검사합니다.
ㄺ·ㄼ 받침 형용사에서는 어간을 유지한 `-아/어`와 `-으니`를 확인하고 두 사전에서
전체 형용사의 같은 뜻을 직접 가리키는 `히다` 사동을 대조합니다.
ㄱ·ㅍ 받침 형용사는 같은 활용과 사전 조건에서 `이다` 사동을 대조합니다.
ㅈ 받침 동사와 형용사는 규칙 활용과 결과 동사의 `추어·춰·추니`를 확인한 뒤 전체어의
직접 사동 지시와 뜻 번호를 두 사전에서 대조합니다.
규칙 동사와 ㄹ 탈락 용언, 르 불규칙 동사, 모음 교체 사동과 ㅐ·ㅔ·ㅗ·ㅚ·ㅜ·ㅣ·ㅟ 어간, ㅈ 받침의 `-추-` 사동에서 두 사전 모두 결과어에 원뜻을 그대로 되풀이하면 별도 검토에 남깁니다.
기초사전의 직접 파생으로 확인한 쌍은 기존 근거를 사용합니다.
뜻 참조의 표제어 끝에 붙은 밑줄 한 개는 분리합니다. 표준의 인용 뒤에 ‘의 ’가 빠지면
우리말샘의 온전한 지시와 원뜻·결과 번호, 표기, 방향, 지시 앞의 풀이를 대조합니다.
`python3 tools/nikl-lexicon/audit_voice_senses.py "$stdict" "$opendict" "$output/pairs.tsv"`로
두 사전의 정형 참조와 형태 일치 여부를 별도 파일에 출력할 수 있습니다.

직접 검토한 피·사동은 `reviewed-voice-senses.tsv`에서 표준국어대사전 단어 ID와
우리말샘 뜻 ID를 짝지어 관리합니다. 각 행은 원형에서 결과 동사로 향합니다.
뜻풀이의 문형과 용례에서 행위자·대상 변화가 일치하는 뜻을 기록하고 용례가 없으면
해당 뜻의 피·사동 참조와 문형을 대조합니다. 분류기는 두 사전의 일반어 원천 행을
확인하고 동일한 원형·품사·결과어의 근거를 합칩니다. 두 표에서 서로 다른 뜻 쌍은
함께 보존하고 같은 뜻 쌍이 중복되면 생성을 중단합니다.

`benchmark_voice.py`는 기준 작업 트리와 현재 생성기에 같은 기초사전 항목을 전달합니다.
XML 해석 후 피·사동 참조 생성만 예열 한 쌍, 교대 21쌍으로 재고 소요 시간과 참조 ID를 저장합니다.

```sh
python3 tools/nikl-lexicon/benchmark_voice.py "$baseline" "$krdict" "$output/voice.json"
```

```sh
scripts/build-enriched-predicates.sh
```

생성은 `target` 아래 reusable candidate를 먼저 만들고 배포 크기를 검증한 뒤
설치합니다. 실패한 candidate는 보존합니다. 사전 데이터를 다시 만들지 않고 검증
정책만 적용하려면 다음 명령을 사용합니다.

```sh
scripts/install-enriched-predicates.sh target/kfind-enriched-candidate.XXXXXX
```

고정 ZIP이 `~/Downloads` 밖에 있으면 `KFIND_NIKL_DOWNLOADS`를 지정합니다. Snapshot은
`${KFIND_NIKL_CACHE:-${XDG_CACHE_HOME:-~/.cache}/kfind/nikl}`에 한 번 풀고 SHA-256이
같은 동안 재사용합니다. Raw snapshot과 사전 용례는 저장소에 복사하지 않습니다.

## 합성 동사 후보 조사

Python 3.11 이상에서 고정 ZIP 세 개를 직접 읽습니다. MeCab 압축 파일과
배포용 성분 사전을 준비하고 저장소 루트에서 실행합니다.

```sh
t=tools/nikl-lexicon
out=target/compound-audit/run1
python3 "$t/compound_sources.py" "$out" target/mecab-ko-dic-2.1.1-20180720.tar.gz
cargo run --manifest-path "$t/classifier/Cargo.toml" --release --locked -- \
  --compound-forms "$out" target/pred-data/morphology-component-compact.kfc
python3 "$t/compound_mine.py" "$out"
```

`sources.json`의 판본과 `evidence.tsv`의 사전·원천 ID로 원표제어와 뜻 번호를 조회합니다.
`forms.tsv`는 생성한 연결형과 과거형, `whole-vv.tsv`는 성분 사전의 단일 VV,
`segments.tsv`는 MeCab의 분절 대조 자료입니다. `candidates.tsv`의 키는 전체어,
선행 표제어, 연결형, 후행 표제어, 한글 음절 경계와 품사입니다. `direct`는 어원에
두 어간과 연결 어미가 명시된 사전, `rules`는 연결형을 복원한 경로입니다.
`inferred`에는 활용 진단으로 분류할 수 없어 기본 생성기를 적용한 표제어가 포함됩니다.
겹친 경계는 전체어로, 중첩 분절은 앞뒤 표제어를 다시 전체어로 조회합니다.
관계가 특정되지 않은 표지는 `observations.tsv`에서 확인합니다.

`complete.tsv`에는 활용 부류별 기본형·연결형·과거 종결형·현재 관형형이 있습니다.
`compound_review.py`는 같은 부류 안에서 네 형태가 후행 동사와 정렬되는지 검사합니다.
표준사전 동형어별 경계와 MeCab 분절, 경쟁 관계, 보조 용언 여부를 `review.tsv`에
기록합니다. `proposal`은 원천을 대조할 검토 후보입니다. 검색 결과와 판정은
`paths.tsv`와 `causes.tsv`, 절단 진단은 `cuts.tsv`에서 확인합니다.
`compound_sample.py`는 표준사전 전체어를 표집합니다. 표본은
[고정 검토 자료](../morph-compare/predicates/generalization/reserve.tsv)와 대조합니다.

부사와 파생 용언은 `data/rules/nikl-adverb-predicate-components.tsv`에서 관리합니다.
한 행은 검토 후 제품에 채택한 어기, 접미사, 결과 품사와 근거 한 건입니다.
`stdict`, `krdict`, `opendict` 뒤에 원형과 결과 항목 번호를 `>`로 연결합니다.
특정 뜻에 한정하면 항목 번호 뒤에 점과 뜻 번호를 붙입니다.
같은 결합에 근거가 여러 개면 각각 기록합니다. 마지막 근거를 지우면 결합이 사라집니다.
`python3 tools/nikl-lexicon/adverb_table.py`로 검색 표를 생성하고
`python3 tools/nikl-lexicon/adverb_table.py --check`로 일치 여부를 확인합니다.
생성기는 완성형 한글의 첫 두 UTF-8 바이트가 같은 어기들의 시작 위치를 기록합니다.
각 어기의 접미사와 결과 품사 조합은 한 바이트의 비트 집합으로 표시합니다.
같은 집합을 가진 어기들은 생성기가 만든 접미사 목록을 공유합니다.
검색기는 해당 구간에서 어기 전체를 이진 탐색한 뒤 등록된 접미사와 결과 품사를 확인합니다.

직접 기록한 `data/rules/compound-verbs.tsv`, 후행 동사 성분과 완전한 활용을 요구하는
`data/rules/compound-heads.tsv`, 전수 판정에서 개별 승인한
`data/rules/compound-reviewed.tsv`를 `python3 tools/nikl-lexicon/compound_table.py`로 합칩니다.
개별 승인은 관계 키와 검토 행의 SHA-256을 대조합니다. 원천이 바뀌면
`python3 tools/nikl-lexicon/compound_release.py 기존표 새표 차이.tsv`로
검토표의 추가·삭제와 출처·경쟁·활용 변화를 확인하고 해당 관계를 재검토합니다.
`--check`로 검토 자료와의 일치를 확인합니다. 원본이 없는 환경에서는
`python3 -m unittest discover --start-directory tools/nikl-lexicon/python --pattern 'test_*.py'`로
소형 입력의 정규화와 대안 분절, 활용 교차 검증을 실행합니다.

## 어미 catalog

`scripts/audit-nikl-endings.sh`는 같은 snapshot에서
`data/rules/nikl-modern-endings.tsv`를 생성합니다. 한국어기초사전과
표준국어대사전의 어미 표제어를 runtime catalog로 사용하고, 우리말샘 ID는
provenance로 보존합니다. 생성 파일에는 정규화 표면형, 원 표제어, 문법 범주와
source record ID만 들어 있습니다.

Runtime compiler는 catalog를 어휘 목록으로 사용합니다. 모든 어미를 모든 어간에
결합하는 허가 목록으로 사용하지 않습니다. 종성 조건, 불규칙 교체, 어미 순서,
보조 용언 경로와 전체 표제어 충돌은 별도 구조 조건입니다.

### 검색 범위 검사

`audit_ending_runtime.py`는 catalog의 모든 표면형을 순회합니다. 고정 사전의
용례에서 어미 위치와 용언 표제어가 정렬되는 사례를 runner 입력으로 만듭니다.
사전이 본말을 명시한 준말은 본말 용례에서 검사 입력을 만들 수 있습니다.
`--kiwi`를 지정하면 외부 형태 분석으로 용언 후보를 보강합니다. 이 경우
`tools/morph-compare/external/Dockerfile`에 지정된 Kiwi와 모델 버전을 사용합니다.
결과는 `target` 아래에 저장하며, 자동 정렬 결과는 어미 결합 규칙을 검토할 후보로 사용합니다.
Kiwi가 지정사 `이`의 원문 위치를 식별하면 체언 뒤의 지정사부터 어절 끝까지 비교합니다.
자동 정렬이 어려운 용례는 `--reviewed`로 추가합니다. TSV 열은 `ending`, `query`,
`pos`, `surface`, `source_id`, `alignment`, `text` 순서이며 `surface`의 첫 출현을 표적으로
사용합니다.

```sh
downloads=${KFIND_NIKL_DOWNLOADS:-"$HOME/Downloads"}
cache=${KFIND_NIKL_CACHE:-"${XDG_CACHE_HOME:-"$HOME/.cache"}/kfind/nikl"}
output=target/ending-runtime
python3 tools/nikl-lexicon/audit_ending_runtime.py \
  --krdict "$downloads/전체 내려받기_한국어기초사전_xml_20260619.zip" \
  --stdict "$downloads/전체 내려받기_표준국어대사전_xml_20260705.zip" \
  --opendict "$downloads/전체 내려받기_우리말샘_xml_20260702.zip" \
  --cache-dir "$cache" --catalog data/rules/nikl-modern-endings.tsv \
  --output-dir "$output"

cargo build --release --locked --manifest-path tools/morph-compare/runner/Cargo.toml
runner=tools/morph-compare/runner/target/release/morph-benchmark-runner
for boundary in smart any; do
  "$runner" boundary full-pos "$boundary" "$output/cases.jsonl" "$output/$boundary.json"
done
python3 tools/nikl-lexicon/report_ending_runtime.py \
  --directory "$output" --revision "$(git rev-parse HEAD)"
```

Runner에는 `KFIND_FULL_POS_LEXICON`, `KFIND_ENRICHED_PREDICATES`와
`KFIND_COMPONENT_RESOURCE`로 사용하는 사전과 component 파일을 전달합니다.
`report.json`은 어미별 전체 일치, 부분 일치, 누락, 용례 정렬이 필요한 항목과
표준어 참조 표제어를 기록합니다. 표적 범위의 일부만 반환하는 결과도 검색 근거와 함께
남습니다.

## 뜻풀이별 문형 조회

`predicate_frames.py`는 고정 한국어기초사전에서 용언의 항목 ID, 뜻풀이 ID,
문형 원문, 문형 주석과 용법 참고를 추출합니다. 별도 TSV를 생성하고 NFC
표제어와 세부 품사 `VV·VA·VX`로 가능한 뜻풀이를 모두 조회합니다. 보조
동사와 보조 형용사는 원천 품사 열에서 구분합니다. 한 뜻풀이에 문형이
여러 개 있거나 문형이 비어 있는 경우도 보존합니다.

```sh
mkdir -p target/predicate-frames
python3 tools/nikl-lexicon/predicate_frames.py export \
  "$HOME/Downloads/전체 내려받기_한국어기초사전_xml_20260619.zip" \
  > target/predicate-frames/krdict.tsv
python3 tools/nikl-lexicon/predicate_frames.py lookup \
  target/predicate-frames/krdict.tsv VV:걷다 VX:보다
```

조회 결과의 슬롯은 번호, 표지 변이, 괄호로 명시된 선택성을 담습니다.
해석하지 못한 토큰과 위치는 `unresolved`에 남습니다. 괄호가 없는
슬롯의 표면 실현 여부와 어순은 문형 조회에서 판단하지 않습니다.
뜻풀이 선택과 검색 반환은 별도 판정입니다. 생성물에는
[국립국어원 데이터 고지](../../data/enriched/NOTICE.md)를 적용합니다.

Rust 런타임의 선택적 문형 자원은 같은 원천 ZIP에서 별도로 생성합니다.
`compile`은 ZIP의 SHA-256을 확인하고 정렬된 뜻풀이와 파싱된 슬롯을
바이너리로 내보냅니다. Rust 검사기는 모든 표제어·품사의 조회 결과와
초기화·조회 지연을 확인합니다.

```sh
scripts/build-predicate-frames.sh \
  "$HOME/Downloads/전체 내려받기_한국어기초사전_xml_20260619.zip" \
  target/predicate-frames
cargo run --locked --release -p kfind-data --bin kfind-data-inspect-predicate-frames -- \
  target/predicate-frames/krdict.kfpf VV:걷다 VX:보다
```

`krdict.kfpf`는 `MANIFEST.json`, `NOTICE.md`와 함께 배포합니다.
Contextual 엔진에 문형이 필요할 때 파일의 bytes를 명시적으로 전달합니다.

## 조사 catalog

`scripts/audit-nikl-particles.sh`는 같은 snapshot에서
`data/rules/nikl-modern-particles.tsv`와 runtime coverage report를 생성합니다.
구조화한 표제어, 품사, 상태와 source ID만 사용하며 정의와 용례는 수집하지
않습니다.

Catalog는 원자 조사 어휘와 host class를 기록합니다. 조사 결합은
`data/rules/particles.toml`의 role, host와 transition으로만 허용합니다. 예를 들어
`까지도`는 새 원자형이 아니라 `까지 → 도` 연쇄입니다.

## 어휘 항목 audit

`audit_lexemes.py`는 명시한 표제어를 세 snapshot에서 찾아 구조화 품사와 lexical
relation을 JSON으로 기록합니다. 사전 기반 표제어·파생·준말 근거와 corpus 용례나
자유 text 정의를 구분해야 하는 failure triage에 사용합니다.

`audit_attested_nominal_usages.py`는 표준국어대사전의 접미사 뜻풀이와 독립 명사
표제어를 연결한 목록에서 한 단어로 제시된 용례를 추출합니다. `--stdict`에 고정 ZIP,
`--cache-dir`에 사전 캐시를 지정하면 표제어·뜻풀이 식별자를 포함한 Rust 목록을 표준 출력으로
기록합니다.

`audit_bound_si_hosts.py`는 표준국어대사전에서 `-시(視)`가 붙은 표제어와 동형 명사를
대조합니다. 기본 출력은 검색에 사용하는 Rust 목록이고, `--format fixture`는 명사
질의의 음성 회귀 TSV를 출력합니다.
고정 판본을 풀어 둔 캐시는 `--cache-dir "$CACHE"`로 검산합니다. `--stdict`로 ZIP을
지정할 수도 있습니다. 같은 위치에서 다른 원어의 명사가 성립하면 조사와 결합한
명사 성분을 보호하며, `하다` 결합은 별도 열에 기록합니다.

```sh
python3 tools/nikl-lexicon/audit_bound_si_hosts.py --cache-dir "$CACHE" | cmp - data/rules/stdict-bound-si-hosts.rs
python3 tools/nikl-lexicon/audit_bound_si_hosts.py --cache-dir "$CACHE" --format fixture | cmp - data/fixtures/bound_si_span_cases.tsv
```

`audit_bound_nominal_prefixes.py`는 표준국어대사전의 붙임표, 원어, 품사와
동형 표제어를 대조합니다. 첫 성분의 독립 명사가 같은 원어를 쓰고 전체 명사의 뜻풀이를
사전 의미 번호로 직접 가리키면 접두사 분절을 생성하지 않습니다.
`--stdict`에 고정 ZIP, `--cache-dir`에 사전 캐시를 지정하면
`대-` 결합 명사와 해당 표제어 번호를 TSV로 출력합니다. 이 값은
[`stdict-bound-dae-prefix-usages.rs`](../../data/rules/stdict-bound-dae-prefix-usages.rs)에 대응합니다.
`--component`는 첫 성분의 접사 표제어와 원어가 일치하는 결합 명사를 추출합니다.
고유어 접두사는 접사 표제어에 제시된 단어 용례와 유일한 명사 표제어의 붙임표가
일치할 때 추출합니다. 두 분절을 공통
[`stdict-nominal-prefix-components.csv`](../../data/rules/stdict-nominal-prefix-components.csv)로
출력합니다. CSV의 표제어 번호와 정렬된 품사 `XPN`을 component 빌드에 사용합니다.
같은 표제어와 두 성분 경계가 MeCab의 명사 합성어와 일치하면 첫 품사를 `XPN`으로
교정합니다.

`audit_bound_nominal_suffixes.py`는 `--suffix-id`가 가리키는 표준국어대사전의 접미사와
같은 원어의 동형 의존 명사를 대조합니다. 붙임표와 원어가 일치하는 명사 표제어에 다른
분석의 동형 표제어가 없고 MeCab `NNG.csv`의 마지막 성분 범위가 일치하면 표제어 번호와
함께 TSV로 출력합니다. `--stdict`에 고정 ZIP, `--mecab-nouns`에 원본 `NNG.csv`,
`--cache-dir`에 사전 캐시를 지정합니다. `--suffix-id`를 반복하면 한 catalog에
합칩니다. Component 빌드는 이 자료에 정렬된 명사의 마지막 성분을 `XSN`으로
기록합니다.

`adverb_redirects.py`는 MeCab의 `MAG.csv`에서 표준국어대사전과 우리말샘의
모든 부사 뜻이 동일한 규범 표기 뜻번호로 연결되는 표제어를 추출합니다.
두 사전에서 대상 번호의 실제 부사 표기가 일치해야 하며 한국어기초사전에
원래 표기의 독립 부사가 있으면 제외합니다. 빌드할 때는
`data/rules/nikl-adverb-redirects.tsv`의 표제어만 사용합니다.

```sh
python3 tools/nikl-lexicon/adverb_redirects.py "$cache" "$mecab/MAG.csv" --check
```

`nominal_suffix_table.py`는 세 사전의 고정 XML 캐시와 MeCab 원본 `NNG.csv`로
`data/rules/stdict-nominal-suffix-components.tsv` 전체를 생성합니다.

```sh
python3 tools/nikl-lexicon/nominal_suffix_table.py "$CACHE" "$MECAB/NNG.csv" --check
```

`--check`를 빼면 TSV를 표준 출력에 씁니다. 모든 행에서 MeCab 복합 명사의
표면 전체와 마지막 명사 성분 범위가 일치해야 합니다.

- 사람과 약제를 나타내는 접미사(표준 281809·299654)는
  `audit_bound_nominal_suffixes.py`의 표준국어대사전 판정을 사용합니다.
  이 카탈로그는 첫 원어 필드를 사용하므로 혼종어에서 원어가 여러 필드로 나뉘면
  끝 성분의 근거를 모두 포괄하지 못합니다.
- 사람·기관 접미사(표준 254433·252675)는 같은 원어를 가진 한국어기초사전 접사의
  용례와 출처가 있는 직명 합성어의 끝 두 성분에서 후보를 모읍니다.
  표준국어대사전에서 다른 품사, 원어 또는 경계의 동형 표기가 있으면 제외합니다.
- 변화 접미사(표준 379257)는 마지막 원어 필드를 사용하고 우리말샘에서도
  같은 붙임 표기에 다른 분석이 있는지 확인합니다. 띄어 쓴 별도 구는 구분합니다.
  같은 경계와 원어를 지지하는 표준국어대사전 번호는 고정 XML 순서로 보존합니다.
- 노래 접미사(표준 428)는 표준국어대사전과 우리말샘 양쪽에서 같은 원어의
  접미사를 확인합니다. 같은 원어의 독립 명사가 있거나 한쪽이라도 해당 명사의
  끝 분절과 원어를 지지하지 않으면 교정하지 않습니다.

`compound_release.py`는 [재검토표](../morph-compare/predicates/reclass/reclassification.tsv)와
추가 원형의 키, 성립 판정, 근거 행의 SHA-256을 `data/rules/compound-reclassified.tsv`와
대조합니다. `compound_table.py --check`로 생성 결과를 확인합니다.
`Scoped`는 승인한 연결형과 전체어에 한해 활용 근거를 제공합니다.
`compound_scenarios.py`로 사전과 관계 표를 분리해 비교하고
`compound_results.py`로 성분과 전체어의 반환 범위를 검산합니다.

`python3 tools/nikl-lexicon/surname_components.py "$CACHE" --check`는 고정 표준국어대사전
XML에서 한국의 성으로 풀이한 명사와 성씨 뒤에 붙는 문중 접미사를 찾아
[`attested-nominal-compound-components.csv`](../../data/rules/attested-nominal-compound-components.csv)의
성씨 구간을 검증합니다. `$CACHE`는 `stdict` 디렉터리를 담은 사전 캐시입니다.
`--check`를 빼면 다른 성분과 주석을 보존한 CSV 전체를 표준 출력에 씁니다.

`python3 tools/nikl-lexicon/attached_noun_components.py "$CACHE" "$MECAB/NNG.csv" --check`는
같은 CSV에서 앞 명사에 붙는 직업 명사 성분을 검증합니다. 고정 표준국어대사전
485883의 뜻 594415에서 명사 품사와 선행 명사 조건, 붙임 표기를 확인합니다.
우리말샘의 명사 표제어에서 같은 한자와 끝 경계가 명시된 두 성분을 추출한 뒤
MeCab에 이미 정렬된 일반 명사 분절을 제외합니다. 같은 표기와 경계를 지지하는
뜻이 여러 개면 가장 작은 항목 번호를 출처로 기록합니다. 이 번호는 검색에서
뜻을 선택하는 데 사용하지 않습니다. `--check`를 빼면 CSV 전체를 표준 출력에 씁니다.

`python3 tools/nikl-lexicon/regular_connectives.py "$RECORDS"`는 고정 후보의
`records.tsv`에서 기초와 표준의 일반어가 같은 품사와 표기로 제시하는 ㄷ·ㅂ·ㅅ·ㅎ
받침 유지형을 출력합니다. `data/rules/regular-connectives.rs`와 대조합니다.
검색 시에는 이 표와 성분 사전으로 원인 연결형 뒤 지정사 결합을 확인합니다.

`audit_hanja_nominalizer_hosts.py`는 MeCab의 합성 명사 분절을 표준국어대사전의
첫 성분 원어와 대조합니다. `--mecab`에 원본 CSV 디렉터리, `--stdict`에 고정
ZIP, `--cache-dir`에 사전 캐시를 지정하면 확인한 표제어와 식별자를 TSV로 출력합니다.

`audit_doeda_hosts.py`는 표준국어대사전과 우리말샘의 일반어 용언 중
`-되다`의 분절을 표시한 표제어에서 앞 성분과 출처를 추출합니다.
`--stdict`와 `--opendict`에 고정 ZIP, `--cache-dir`에 사전 캐시를 지정하면
[`nikl-doeda-hosts.rs`](../../data/rules/nikl-doeda-hosts.rs)에 대응하는 목록을 출력합니다.
개보수의 결합 용례는 인천연구원 자료에서 확인합니다.
[인천연구원 인천의 근대 체육사](https://www.ii.re.kr/base/board/read?boardManagementNo=18&boardNo=1329)

`audit_change_nominals.py`는 우리말샘에서 마지막 원어 성분이 化이고 어기와
`-화`의 분절이 명시된 일반어 명사를 추출합니다. `--opendict`에 고정 ZIP,
`--cache-dir`에 사전 캐시, `--mecab`에 원본 CSV 디렉터리를 지정합니다.
어기나 전체 명사가 MeCab의 NNG·NNP인 경우를 제외하고
[`opendict-change-nominals.rs`](../../data/rules/opendict-change-nominals.rs)에 대응하는 목록을 출력합니다.

`audit_ha_roots.py`는 표준국어대사전에서 어근 정의가 가리키는 표제어와
일반어 용언의 `-하다` 분절이 일치하는 어근을 추출합니다. `--stdict`에 고정 ZIP,
`--cache-dir`에 사전 캐시, `--mecab`에 원본 CSV 디렉터리를 지정합니다.
`NNG.csv`와 `XR.csv`에 이미 있는 어기는 제외하고
[`stdict-ha-roots.rs`](../../data/rules/stdict-ha-roots.rs)에 대응하는 목록을 출력합니다.

`audit_prefix_ha_hosts.py`는 표준국어대사전과 우리말샘에서 `-하다` 분절이
명시된 일반어 용언의 어기를 접두사 component CSV와 대조합니다.
고정 ZIP 두 개, `--cache-dir`와 `--components`에 해당 CSV를 지정하면
[`nikl-prefix-ha-derivation-hosts.rs`](../../data/rules/nikl-prefix-ha-derivation-hosts.rs)에
대응하는 목록을 출력합니다.
