# 생성 데이터

`lexicon.bin`은 검증된 품사 항목을 `kfind_data::encode_pos_lexicon`으로 encode한
릴리즈 산출물입니다. 생성된 binary는 직접 편집하지 않습니다.

어느 디렉터리에서든 `scripts/build-full-pos.sh`를 실행할 수 있습니다. script는
고정한 source를 내려받고 두 checksum을 검증한 뒤 `data/generated/full-pos`를
생성합니다. 출력에는 생성 manifest와 upstream Apache-2.0 라이선스가 포함됩니다.
`STATS.toml`은 전체 entry, 고유 표제어, 품사별 entry와 품사 충돌 표제어 수를
기록합니다.

`morphology-component-compact.sha256`은 component resource 생성물의 고정
SHA-256입니다. Resource build와 site build가 같은 값을 읽으며 실제 생성물이
달라질 때만 갱신합니다.

`scripts/build-component-resource.sh`는 MeCab-Ko 사전,
표준국어대사전의 접두사·접미사 분석과 [부사 표제어](../rules/stdict-adverb-components.csv),
[별도 출처의 합성어 분석](../rules/attested-nominal-compound-components.csv)을
사용해 component resource를 생성합니다.
두 리소스 생성기는 [국립국어원 사전에 근거한 용언 품사 교정](../rules/mecab-predicate-pos-corrections.rs)을
MeCab-Ko 항목에 적용합니다.
성분 리소스는 활용 분석의 어간과 품사를 함께 대조해 구성 요소와 시작·끝 품사를
교정합니다. full POS를 조회할 때는 구버전의 원천 품사에도 같은 교정을 적용하며,
[동형 본동사](../rules/mecab-adjective-verb-homonyms.rs)는 해당 형용사와 함께 조회합니다.

## 독립 활용 검수

Full POS 생성 시 `review_predicates`가 본용언의 출처·표제어·세부 품사 집합을 검사합니다.
출처는 Full POS의 `full`, 내장 `lexicon`, 확장 `enriched`, 동형 본동사 `homonym`입니다.
신규 원형은 같은 품사의 독립 표제어나 변별 가능한 문헌 활용을 확인합니다.
기존 원형은 원천 오류나 실제 결합 위반과 정상 활용 보존을 확인합니다. 검토한 변경은
[검수표](../rules/predicate-reviews.tsv)에 탭으로 구분한 다섯 열로 기록합니다.
증감(+ 또는 -), 출처, 표제어, VV 또는 VA, 독립 용례나 철회 근거 순입니다.
검수표는 기준 집합과 현재 집합의 차이만 담습니다. 품사 변경은 이전 키 삭제와 새 키 추가로 기록합니다.

`cargo run --locked -p kfind-data --example review_predicates -- data/generated/full-pos/lexicon.bin "$MECAB_DIR"`으로
저장소 루트에서 검사할 수 있습니다. 같은 키 안에서의 활용 규칙 변경과 근거의 타당성은 별도로 검토합니다.

등록을 유지하고 자동 활용 승인만 철회할 때는 [승인 조건](../../specs/query-language.md)을
검증한 뒤 [자동 검수표](../rules/auto-predicate-reviews.tsv)에 기록합니다. 원천은
`$MECAB_DIR`의 VV·VA CSV 1기준 행입니다. 대조행에서 I는 Inflect를 뜻합니다.
검수기는 원천과 기존 교정·독립 근거를 대조하고 검토한 파일의 SHA-256을 확인합니다.
배포 빌드는 품사별로 정렬한 표제어만 사용합니다.
