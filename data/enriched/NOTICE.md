# 국립국어원 유래 데이터 고지

원자료 저작자·제공자는 국립국어원입니다. kfind는 국립국어원이 제공하는
한국어기초사전, 표준국어대사전과 우리말샘의 고정 snapshot에서 다음 데이터를
추출·정규화·선별합니다.

- `data/enriched/predicates.tsv`와 `REPORT.tsv`
- `tools/nikl-lexicon/reviewed-voice-senses.tsv`의 표제어, 품사, 단어·뜻 식별자와 피·사동 관계
- `tools/morph-compare/predicates/audit1335/`의 표제어, 구성 경계, 활용 대조와 사전 식별자
- `data/rules/compound-reviewed.tsv`의 개별 승인 표제어와 분절
- `tools/morph-compare/predicates/reclass/`와 `data/rules/compound-reclassified.tsv`의
  표제어, 문형과 활용 정보, 관계 경계 및 원천 식별자
- `data/lexicon/predicates.tsv`와 `data/rules/eu-drop-roots.rs`의 표준국어대사전
  합성 용언 활용 유형과 어근 경계
- `data/rules/compound-reassessed.tsv`의 표준국어대사전 분절·활용 근거와
  자음 어미 결합 제약(429086, 484304), 관계 안에서만 쓰는 전체어·후행어 쌍(234889, 478264)
- `data/lexicon/predicates.tsv`의 잣다 ㅅ 탈락 활용(표준국어대사전 282266·476263)
- 같은 파일의 ㄷ 교체·ㅅ 탈락 용언과 검증용 활용형의 표준국어대사전·우리말샘
  항목 번호는 `data/rules/predicate-reviews.tsv`의 S·O 열 표기로 확인할 수 있습니다.
- 같은 파일의 맞잇다·연잇다·제겨잇다 활용(표준국어대사전 423686·462891·477177,
  우리말샘 144681·227845·268758, 한국어기초사전 67742)
- `data/rules/eu-drop-roots.rs`의 ㅡ 탈락 어근 경계와 합성 동사 구성 검토에 사용한 한국어기초사전 활용·용례
- `data/rules/compound-verbs.tsv`와 생성한 `compound-verbs.rs`, `tools/morph-compare/predicates/compound-gold.tsv`의
  표준국어대사전 표제어·분절·활용과 항목 식별자
- `data/rules/nikl-modern-endings.tsv`
- `data/rules/nikl-modern-particles.tsv`
- `data/rules/nikl-attached-nominal-suffixes.tsv`
- `data/rules/stdict-nominal-prefix-components.csv`와 component 리소스의 해당 분석
- `data/rules/stdict-nominal-suffix-components.tsv`와 component 리소스의 해당 분석
- `data/rules/attested-unsegmented-nominal-heads.rs`의 단일 명사
- `data/rules/nikl-nominal-boundaries.tsv`의 명사구 구성 및 차용어 경계와 원천 식별자
- `data/rules/nikl-lexical-temporal-nouns.rs`의 기간 명사
- `data/rules/stdict-initial-noun-compound-origins.rs`의 합성어 첫 성분 기원
- `data/rules/nikl-doeda-hosts.rs`의 파생 용언 앞 성분
- `data/rules/nikl-prefix-ha-derivation-hosts.rs`의 접두 파생 명사와 `-하다` 결합
- `data/rules/opendict-change-nominals.rs`의 우리말샘 일반어 명사와 `-화(化)` 분절
- `data/rules/stdict-ha-roots.rs`의 표준국어대사전 어근 정의와 일반어 파생 용언의 분절
- `data/lexicon/predicates.tsv`의 `앞다투다` 동사 항목 (한국어기초사전 66877)
- `crates/kfind-query/src/lexicons.rs`의 자동 질의용 용언 표와 배포 바이너리에
  포함된 해당 자료 (한국어기초사전 / 표준국어대사전 항목 번호)
  - 뽑다 26962 / 440358, 쏟다 62333 / 455126, 씹다 65972 / 455084
  - 씻다 17191 / 455247, 없다 89917 / 454741
- `tools/nikl-lexicon/predicate_frames.py export`로 별도 생성하는 한국어기초사전 문형
- `data/rules/syntax-variant-endings.rs`의 우리말샘 옛말 어미와 해당 원천 ID

가공 과정은 필요한 표제어·품사·활용형·관련 형태와 source ID의 추출, Unicode
정규화, 동형이의 identity 보존, 중복 제거, 현대어·문법 범주 분류와 여러 사전의
근거 대조를 포함합니다. 사전 용례, 정의, 멀티미디어와 발음 자료는 재배포하지
않습니다. 고정한 snapshot 파일명, checksum, 추출 명령과 artifact checksum은
`data/SOURCES.toml`, enriched record 통계는 `MANIFEST.toml`과 `STATS.toml`에
기록합니다.

별도로 생성하는 문형 자료에는 뜻풀이와 문형의 원천 식별자, 문형 원문과
주석, 용법 참고가 포함됩니다.

위 데이터와 이를 변환하거나 내장한 native binary, WebAssembly, npm·Homebrew
package와 site 배포물의 해당 부분은 저작자표시-동일조건변경허락 2.0 대한민국
라이선스(CC BY-SA 2.0 KR)로 배포합니다. 독립적으로 작성한 kfind source code에는
이 데이터 라이선스가 아니라 저장소의 MIT License를 적용합니다.

- [한국어기초사전 저작권 정책](https://krdict.korean.go.kr/kor/kboardPolicy/copyRightTermsInfo)
- [표준국어대사전 저작권 정책](https://stdict.korean.go.kr/join/copyrightPolicy.do)
- [우리말샘 저작권 정책](https://opendict.korean.go.kr/service/copyrightPolicy)
- [CC BY-SA 2.0 KR](https://creativecommons.org/licenses/by-sa/2.0/kr/)

국립국어원은 kfind를 보증하거나 후원하지 않습니다.

## 합성 명사 검증 출처

Component 리소스의 `홈쇼핑` 명사 분절은 표준국어대사전의
`홈 쇼핑`(374325), `홈`(379267), `쇼핑`(194204) 표제어에서 확인했습니다.

`군복무`의 명사 성분은 우리말샘 `군 복무`(840051)와
표준국어대사전 `군`(40063), `복무`(437299)에서 확인했습니다.

`군일`의 접두사 분절은 표준국어대사전 `군-`(40278)와
`군일`(400185)의 표기와 뜻에서 확인했습니다.

굳어진 관형형 `군`은 국립국어원 온라인가나다 321212와 상담 사례 8012,
접두사 `군-`의 결합은 온라인가나다 311672와 《새국어생활》 2001년
여름호 139쪽에서 확인했습니다. 접두사 `정-`의 결합은 한국어기초사전
601975의 분절을 사용합니다.

`대부분`의 접두사 품사는 국립국어원 어휘의미 말뭉치 연구 분석 사업에서,
`대프랑스`의 결합은 표준국어대사전 412086과 79514에서 확인했습니다.
`원-`의 결합은 한국어기초사전 72699를 사용합니다.

`당분`, `영양분`, `자양분`, `철분`, `철분제`의 접미사 분절은 한국어기초사전의
`-분`(70379), `철`(24954), 표준국어대사전 `철분제`(490685)와
온용어 `철분제`(2487159)를 참고했습니다.

Component 리소스의 `일왕` 분절은 UD Korean-PUD 기여자들의
`w01095092`, `w01095093` 주석을 대조해 작성했습니다.
[Korean-PUD 원문](https://github.com/UniversalDependencies/UD_Korean-PUD/blob/e942f9c5e9351f37bcb8f202bb9df70f78c60d35/ko_pud-ud-test.conllu) · [원자료 CC BY-SA 3.0](https://github.com/UniversalDependencies/UD_Korean-PUD/blob/r2.18/LICENSE.txt)
