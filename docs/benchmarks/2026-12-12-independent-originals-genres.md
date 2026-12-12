# 행정·문학·정책기사 원문의 무품사 검색

문서 4건에서 발췌문 4개를 골라 무품사 질의 10개와 UTF-8 정답 범위를 부여했습니다.
법령은 각 조문의 한 문장, 기사는 제도 설명의 한 문장, 문학은 1926년 시집의 한 행을
사용했습니다. 문학 원문의 한자와 당시 표기를 보존했습니다. 양성 질의 6개의 정답 범위
7개와 의미상 인접하지만 해당 단어가 없는 음성 질의 4개를 실행 전
`32feb689f84186ef877e6f9a8c72e5ef13a9f061`에 고정했습니다.
[질의·원문·정답](../../tools/morph-compare/recovery/independent-originals-genres.jsonl)

| 영역 | 원문 및 판본 | 사용 근거 |
| --- | --- | --- |
| 행정 | 대한민국, 행정절차법 제23조 제2항, 법률 제18748호, 2023년 3월 24일 시행 | [국가법령정보센터 원문](https://www.law.go.kr/lsLinkCommonInfo.do?lsJoLnkSeq=1016111783) · [저작권법 제7조 제1호](https://www.law.go.kr/lsLinkProc.do?joNo=000700&lsClsCd=L&lsNm=%EC%A0%80%EC%9E%91%EA%B6%8C%EB%B2%95&mode=11) |
| 행정 | 대한민국, 공공데이터법 제17조 제1항, 법률 제21392호, 2026년 8월 28일 시행 | [국가법령정보센터 원문](https://www.law.go.kr/LSW/lsLinkCommonInfo.do?chrClsCd=010202&lsJoLnkSeq=1020989551) · [저작권법 제7조 제1호](https://www.law.go.kr/lsLinkProc.do?joNo=000700&lsClsCd=L&lsNm=%EC%A0%80%EC%9E%91%EA%B6%8C%EB%B2%95&mode=11) |
| 문학 | 한용운, 《님의 침묵》 〈복종〉, 1926년, 원문 전사 | 보호기간이 만료된 출판 원문. [고정 원문 전사](https://ko.wikisource.org/w/index.php?oldid=430625) · [1926년 초판 영인본 색인](https://ko.wikisource.org/wiki/색인:CNTS-00076805684_님의_沈黙.pdf) |
| 정책기사 | 대한민국 정책브리핑, 〈영화 할인권부터 단기 육아휴직까지…하반기 달라지는 제도〉, 2026년 6월 30일 | [공공누리 제1유형이 표시된 기사 본문](https://www.korea.kr/news/policyNewsView.do?newsId=148967360) · [출처표시 조건](https://www.kogl.or.kr/info/licenseType1.do) |

기존 기술 문서 교정 6건과 고정 자연 원문 평가의 문서 및 저자를 대조했습니다.
KSL train/dev/test, KoLLA v2, KAIST dev/test, GSD train/dev/test, PUD test의 원문
30,476행에서는 NFC 정규화 뒤 공백과 문장 부호를 없앤 발췌문이 포함된 행이 0개였습니다.
법령 2건은 같은 발행 주체의 별개 법률입니다. 확인한 코퍼스의 범위는 원문 발췌의 중복을
점검하는 데 사용했습니다. 영역별 문서 1~2건은 편의 표본이며, 개발에 등장한 표제어·문법
계열 전체와의 분리는 검증 범위 밖입니다.
[기술 문서 교정 6건](2026-12-12-git-corrections-reserve.md) ·
[고정 자연 원문 평가](../../tools/morph-compare/recovery/independent-standard-morphology-release.jsonl)

## 정확한 원문 범위

표의 범위 점수는 TP/FP/TN/FN과 precision/recall/F1(%) 순서입니다. 지정된 core 또는
token의 UTF-8 바이트 범위를 완전히 일치시킨 경우를 TP로, 음성 질의에 반환이 없는 경우를
TN으로 셌습니다. 계약 보정 0건이며 두 점수가 같습니다. Smart, Precise, Fuzzy,
Fuzzy+Precise 각각의 반환 core·token, 종료 상태와 진단을 대조해 동일함을 확인했습니다.

| 영역 | Raw | 계약 | 질의 범위 집합 정확도 |
| --- | --- | --- | --- |
| 행정 | 5/0/2/0 · 100/100/100 | 5/0/2/0 · 100/100/100 | 6/6 |
| 문학 | 1/0/1/0 · 100/100/100 | 1/0/1/0 · 100/100/100 | 2/2 |
| 정책기사 | 1/0/1/0 · 100/100/100 | 1/0/1/0 · 100/100/100 | 2/2 |
| 합계 | 7/0/4/0 · 100/100/100 | 7/0/4/0 · 100/100/100 | 10/10 |

모드마다 양성 6/6에 결과가 있었고, 반환이 없는 양성 및 검증 미완료는 각각 0/6,
0/10이었습니다. 정답 지정 범위별로 core는 2/2, token은 5/5였습니다. Fuzzy의 추가
회수 범위와 추가 오탐은 각각 0개입니다. 문학 행에는 역사적 표기가 포함되며, 이 평가에서
검색한 형태는 현대 표기에도 있는 `아니지만`입니다. 문학의 역사적 철자 복구, 민간 언론 기사,
일반 행정 업무 문서, 형태 규칙 출처의 정확도와 전체 문서에서의 성공률은 별도 평가가
필요합니다. [네 정책의 좌표·진단 원시 기록](assets/2026-12-12-independent-originals-genres.jsonl)

## 재현

Apple M1 Max arm64, macOS 26.6.2(25G83), Rust 1.97.0, Node.js 26.11.1을 사용했습니다.
Native 소스는 `d9ce07a8af774e3a4ebde5b28f30e7b30aff5dd9`입니다. Native SHA-256은
`845a24d6c08a62188491b7f3c581f652312b5981a3aebfdc36400d5d29a13785`,
정답 파일은 `febf9d60a7cd25c85803bab0f6315d37e75ef65b2daf67e117cb4112804ecf98`,
원시 기록은 `0ca75183c558a3868be1253a8ae25636a348985d798c9be953d8342d874b6d44`입니다.
각 질의와 정책 조합을 한 번 실행했습니다. 시간과 메모리 계측은 이번 실행 범위에서
제외했습니다. [Full POS, Compact component, 보강 용언, 문형 자료의 SHA-256](2026-12-11-integrated-stability-audit.md#대용량과-산출물)

```sh
cargo build --locked --release --features contextual-evidence --bin kfind
scripts/benchmark-run.sh run --name natural-genre-reserve -- \
  node tools/morph-compare/recovery/independent-standard-morphology.mjs \
  target/release/kfind RESOURCE_DIR \
  tools/morph-compare/recovery/independent-originals-genres.jsonl
```
