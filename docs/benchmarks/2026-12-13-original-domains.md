# 분야별 무품사 검색과 학습자 교정 대조

기준 커밋 `79666902c6958fdd0d9d9a69c4ba310b8c4d5dc9`에서 일반 원문 42개에 대한
Smart 질의 125개 중 123개가 지정한 범위를 모두 반환했습니다. Fuzzy에서는 뉴스의 음성
질의 한 개가 추가로 일치했습니다. 학습자 원문 6개는 양성 6개 중 2개, 교정문은 6개를
찾았습니다. 검증 미완료는 네 정책을 합쳐 0/596입니다.

## 표본과 분리 기준

[표적과 대조 질의](../../tools/morph-compare/recovery/original-domains.tsv)를 먼저 정하고
[고정 커밋의 원문](../../tools/morph-compare/recovery/original-domains.mjs)을 읽었습니다.
한 문서 단위는 제목·댓글·질문·학습자 문장 한 개 또는 서로 다른 파일의 한 줄입니다.
원문 48개에 각각 2~3개 질의를 부여하고 학습자 교정문 6개에 같은 질의를 적용했습니다.

| 분야 | 출처 | 추출 단위 |
| --- | --- | --- |
| 뉴스·커뮤니티 | [Korean Hate Speech](https://github.com/kocohub/korean-hate-speech/tree/f8d05dce2b22007bb149e5139c0060c68ad8f94b) | dev 연예 기사 제목 6개, train 댓글 6개 |
| 구어체 | [Chatbot Data](https://github.com/songys/Chatbot_data/tree/4cf20d13fc46f5037fd1c531cd566e2dd9f72974) | 질문 6개 |
| 기술 문서 | [모던 JavaScript 튜토리얼](https://github.com/javascript-tutorial/ko.javascript.info/tree/2489814d15d09791bf6edfe00774ce0171e3bd1e/1-js) | 문서 6개 |
| 코드 주석 | [길벗 딥러닝 예제](https://github.com/gilbutITbook/080228/tree/452ef40583e765c86c3827d825d8f23bbf7ae2bf/deeplearning/deeplearning_class/py) | Python 파일 6개 |
| 업무 문서·혼합 언어 | [우아한테크코스](https://github.com/woowacourse/woowacourse-docs/tree/e41603d1f0cf930e4dc3d67ed1c1487609843f33) | 운영·검토 지침 6개, 영문과 한글이 섞인 가이드 6개 |
| 학습자 | [KAGAS 공개 예제](https://github.com/soyoung97/Standard_Korean_GEC/tree/dfe0af9db60078edf9e35400d1a9e96148846050/KAGAS/scripts/spellchecker/example_output) | Kor-Learner 4쌍, Kor-Lang8 2쌍 |

기준 커밋의 `data/fixtures`, `tools/morph-compare`, `docs/benchmarks`에서 신규 원천의
저장소명과 자료명을 검색해 기존 사용 기록이 없는 자료를 골랐습니다. KSL train/dev/test,
KoLLA v2, KAIST dev/test, GSD train/dev/test, PUD test 30,476행과 원문·교정문 54개를
NFC로 정규화하고 문자·숫자만 남겨 대조했습니다. 발췌문이 포함된 행은 0개입니다.

기술·주석·업무·혼합 자료는 고정 커밋의 Git blame 작성자 이메일이 각각 3·1·2·1개입니다.
[React·Vue 교정 6건](2026-12-12-git-corrections-reserve.md)의 교정 전후 작성자 12명과
겹친 이메일은 0개입니다. GitHub 계정이 확인되는 18행은 계정 중복도 0건입니다.
뉴스·커뮤니티·구어체·학습자는 개별 작성자를 확인할 수 없어 본문과 자료 출처만 분리했습니다.
두 분야씩 같은 수집처를 쓰는 경우가 있고, 분야마다 6개인 편의 표본에서 한 건은
문서의 16.7%입니다. 기사 본문, 실제 녹취, 회사 내부 문서, 교재 밖의 코드 주석과
전체 개발 말뭉치에 대한 저자 독립성은 검증 범위 밖입니다.

## 질의와 범위

[이전 원문 4개](2026-12-12-independent-originals-genres.md)의 원시 기록 40행에 같은
[집계기](../../tools/morph-compare/recovery/score-original-domains.mjs)를 적용했습니다.
각 정책에서 양성 6개와 음성 4개가 모두 성공했습니다. 한 질의에 `공공기관`이 두 번 나와
정답 범위는 7개입니다. 새 기술 문서의 `에러`도 한 질의에 정답 범위가 3개입니다.

표의 점수는 TP/FP/TN/FN과 precision/recall/F1(%)입니다. 각 점수는 raw와 계약 보정에
공통으로 적용합니다. 계약 보정 0건이며 [기록](assets/2026-12-13-original-domains.jsonl)을
집계하면 각 지표를 두 벌로 출력합니다. 문서는 질의별 일치 유무, 범위는 지정한 UTF-8
좌표의 완전 일치로 판정합니다. 범위 TN은 반환이 없는 음성 질의 수입니다.
질의 성공은 미완료 없이 지정 범위 전체를 정확히 반환한 횟수입니다. Core와 Token은
각각 해당 범위를 지정한 양성 표적의 적중 수입니다. Precise를 추가한 두 정책은 대응하는
기본 정책과 모든 반환 좌표·종료 코드·진단이 같습니다.

| 분야·정책 | 질의 성공 | Core | Token | 문서 raw·계약 | 범위 raw·계약 |
| --- | --- | --- | --- | --- | --- |
| 기존 행정·문학·정책기사 각 정책 | 10/10 | 2/2 | 5/5 | 6/0/4/0 · 100/100/100 | 7/0/4/0 · 100/100/100 |
| 뉴스 Smart | 18/18 | 6/6 | 6/6 | 12/0/6/0 · 100/100/100 | 12/0/6/0 · 100/100/100 |
| 뉴스 Fuzzy | 17/18 | 6/6 | 6/6 | 12/1/5/0 · 92.31/100/96 | 12/1/5/0 · 92.31/100/96 |
| 커뮤니티 각 정책 | 15/17 | 5/5 | 4/6 | 10/0/6/1 · 100/90.91/95.24 | 9/1/6/2 · 90/81.82/85.71 |
| 기술 각 정책 | 18/18 | 8/8 | 6/6 | 12/0/6/0 · 100/100/100 | 14/0/6/0 · 100/100/100 |
| 구어체·주석·업무·혼합 각각, 각 정책 | 18/18 | 6/6 | 6/6 | 12/0/6/0 · 100/100/100 | 12/0/6/0 · 100/100/100 |
| 신규 일반 원문 Smart | 123/125 | 43/43 | 40/42 | 82/0/42/1 · 100/98.80/99.39 | 83/1/42/2 · 98.81/97.65/98.22 |
| 신규 일반 원문 Fuzzy | 122/125 | 43/43 | 40/42 | 82/1/41/1 · 98.80/98.80/98.80 | 83/2/41/2 · 97.65/97.65/97.65 |
| 학습자 원문 각 정책 | 8/12 | 0/2 | 2/4 | 2/0/6/4 · 100/33.33/50 | 2/0/6/4 · 100/33.33/50 |
| 학습자 교정문 각 정책 | 12/12 | 2/2 | 4/4 | 6/0/6/0 · 100/100/100 | 6/0/6/0 · 100/100/100 |

## 실패 분포

- 댓글의 지정사 결합 한 건은 `승자네요`의 16..28을 기대했고 16..22만 반환했습니다.
  문서는 적중했고 범위는 FP와 FN이 하나씩 생겼습니다.
- 댓글의 `울었네요` 57..69는 바로 붙은 `ㅠㅠ`와 뒤 어절 때문에 누락됐습니다. 별도 대조에서
  어미 뒤를 띄우면 반환했고 `ㅠㅠ`만 붙여도 누락됐습니다. 비표준 경계 한 건으로 분류했습니다.
- Fuzzy는 기사 제목의 `웃는` 73..79를 `울다`에 반환했습니다. 상세 진단은
  `hangul-typo.remove-jamo`가 받침을 지워 `우는`을 만들고 `ending.present-adnominal`을
  검증한 비용 1의 복구입니다. 정상 관형형을 바꾼 오탐 한 건입니다.
- 학습자는 조사 차이 2건에서 명사를 찾았습니다. 관형형 누락 1건, 표기 차이 1건,
  어휘 대체 2건은 찾지 못했습니다. 어휘 대체는 `옆 → 주변`, `검토하고 → 지적하고`입니다.
  교정자의 어휘 선택을 표적으로 삼은 결과를 포함하므로 KSL 철자 복구와 분리합니다.

## 재현

macOS 26.6.2 arm64, Rust 1.97.0, Node.js 26.15.0에서 정책별 한 번씩 실행했습니다.
실행 시간과 RSS는 측정하지 않았습니다. 리소스는 [기준 해시](2026-12-11-integrated-stability-audit.md#대용량과-산출물)의
Full POS, Compact component, 보강 용언, 문형 자료를 사용했습니다.
바이너리 SHA-256은 `b693739a04eec846f1bea0551bb8589c1c9dec7e5ccf10534fbdb9e4d118f71c`,
생성한 정답은 `4b1994de1ad8635b97693a0e32b63076835ce7cf6816a73d6db944ac17c6f7be`,
원시 기록은 `0b0c2a9c57564cda4b212543350fbb297933475c792eb72a251684c35b6de7e3`입니다.

```sh
suite=tools/morph-compare/recovery
export CARGO_TARGET_DIR="$PWD/target/evaluation/79666902c"
cargo build --locked --release --features contextual-evidence --bin kfind
node "$suite/original-domains.mjs" |
  scripts/benchmark-run.sh run --name domains-reserve -- \
  node "$suite/independent-standard-morphology.mjs" "$CARGO_TARGET_DIR/release/kfind" RESOURCE_DIR -
node "$suite/score-original-domains.mjs" < docs/benchmarks/assets/2026-12-13-original-domains.jsonl
node "$suite/score-original-domains.mjs" < docs/benchmarks/assets/2026-12-12-independent-originals-genres.jsonl
```
