# 여러 문단과 댓글의 검색 범위

검색 빌드는 [출력](2026-12-13-output-stability.md), [원문 경쟁](2026-12-13-fuzzy-source.md),
[의문형](2026-12-13-questions.md), [주석](2026-12-13-comment-projection.md)을 합친
Git crates 트리 `40848103e69af02c1ed9717af7777f4fcd830699`다.
CLI SHA-256은 `3e0b3fa711b9a83399a61ef4f10433087285353da74babc7534deb662d6dbe7c`다.

[기존 596개 실행](2026-12-13-original-domains.md)은 회귀 자료로 유지한다.
새 표본은 기존 자료와 같은 출처의 다른 원문을 사용했다.
[생성기](../../tools/morph-compare/recovery/long-originals.mjs)는 고정 커밋에서 결제
시스템 검토 문서와 변수·상수 기술 문서 전문(각각 3254자와 8186자),
커뮤니티 dev 댓글 128·146·268·406행을 가져온다. Raw에서 문서별 질의 3개,
총 18개를 Smart, Precise, Fuzzy, 병용으로 실행했다. 72회 모두 검증을 마쳤다.

반복 대상은 결제 19곳, 상자 9곳, 상수 16곳이다. 결재·상주 등의 음성 대조,
`걷다`의 이동 문맥, 명사 `가게`, 붙여쓰기와 철자 오류를 포함한다.
단일 작성자나 도메인에 대한 일반화 성능을 추정하기에는 표본이 작다.

## 결과

네 정책의 TP/FP/TN/FN과 P/R/F1(%)이 각각 같았다.

| 단위 | raw | 보정 |
| --- | --- | --- |
| 문서·질의 | 11/0/5/2 · 100/84.62/91.67 | 11/0/5/2 · 100/84.62/91.67 |
| 범위 | 56/1/5/3 · 98.25/94.92/96.55 | 57/0/5/3 · 100/95/97.44 |

정답 생성에서 완성형으로만 표시한 `결제`의 분해 자모 표기 한 건(3071..3086)을
검토했다. 원문 바이트를 보존하고 각 표적의 NFD 표기도 포함하면 정답이 59→60개가
된다. 원래 관측의 범위를 두 정답에 대조했다.

세 누락은 댓글에 있었다. `걷다보니까`의 `걷다`는 뒤의 보조 용언이 붙었다.
`안햇으면`에서 `했으면`을 찾으려면 부정 부사의 경계와 받침을 함께 고쳐야 한다.
`군인이여`의 `군인`은 지정사와 호격 해석이 가능하며 이 문맥의 구어 표기를
판정할 근거가 부족하다. 세 건 모두 원래 누락으로 유지한다.

## 재현

macOS 26.6.2 arm64, Rust 1.97.0, Node 26.15.0에서
[같은 사전](2026-12-13-irregular-bieup.md)을 사용했다.
기본과 보정 정답 SHA-256은
`960c69ecf9d2e648482c4d5d9cb5578ee1d241d9767836202304c9a561cd13aa`,
`00a80eeff77bb3622901fe8a93b0a74c703555a9c81a0decd055adbab6bb9a31`,
기본 관측은 `c67b5132a543588191f267202b00b3d9c094025c2a3685436d2d6657b9006f6b`다.
아래 명령은 정답별 점수를 별도로 출력한다.

```sh
cargo build --release --locked -p kfind-cli --features robust,contextual-evidence --bin kfind
suite=tools/morph-compare/recovery
for flags in '' '--canonical-gold'; do
  node "$suite/long-originals.mjs" $flags |
    node "$suite/independent-standard-morphology.mjs" "$BIN" "$DATA" - |
    node "$suite/score-original-domains.mjs"
done
```
