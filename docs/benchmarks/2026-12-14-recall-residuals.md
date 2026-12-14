# 학습자 원문의 Fuzzy Recall 누락

89614de408a97df20138b5e8751a01ea7b006bdf, macOS arm64, Rust 1.97.0 release와
Node 26.15.0으로 [통합 평가](2026-12-14-fuzzy-policy.md)의 고정 JSONL을 재생했다.
[KSL](2026-12-11-ksl-independent-natural-errors.md)과 [KoLLA](https://zenodo.org/records/15287129)는
개발에 사용했다. 각 문장의 표적과 별도 음성 질의에서 **한 범위 이상 반환**을 적중으로 센다.
문서 단위 TP/FP/TN/FN과 P/R/F1(%)이다. 계약 보정 0건으로 두 지표가 같다.

| 자료 | raw | raw P/R/F1 | 계약 | 계약 P/R/F1 |
| --- | --- | --- | --- | --- |
| KSL 원문 | 129/0/202/73 | 100/63.86/77.95 | 129/0/202/73 | 100/63.86/77.95 |
| KSL 교정 | 201/0/202/1 | 100/99.50/99.75 | 201/0/202/1 | 100/99.50/99.75 |
| KoLLA 원문 | 33/0/47/14 | 100/70.21/82.50 | 33/0/47/14 | 100/70.21/82.50 |
| KoLLA 교정 | 47/0/47/0 | 100/100/100 | 47/0/47/0 | 100/100/100 |

전체 token이 표적과 같은 쌍은 표 순서대로 120, 196, 31, 46건이다. 한 표적과
대응시키고 남은 범위는 22, 15, 3, 4건이다. 이 중 다른 위치의 유효한 일치가 있을 수 있다.
KSL 교정문 1건은 [인용 경계 검토](2026-12-11-standard-recovery-structured-final.md)의
‘왜라고’다. 원문 목표 142건까지 문서 13건이 남는다.

KSL 원문 누락 73건의 모든 표적 내부 앵커를 모아 관측한 단계 조합으로 분류했다.
7건은 표적 내부 앵커가 없고 8건은 앵커만 있다. 50건은 앵커와 원문 경쟁만 기록됐다.
분석 입력이 있는 8건 중 6건은 편집의 범위·결합 근거가 부족하고 2건은 분석한 입력과
질의가 일치하지 않는다. 이 중 1건에 원문 경쟁도 있다. KoLLA의 14건은 원문 경쟁 13건과
편집 근거 1건이다. 단계 기록만으로 경쟁을 풀었을 때의 회수량은 알 수 없다.
예컨대 ‘정교가’와 ‘종교가’는 모두 명사에 조사가 결합한다. 교정 이력만으로 일반 입력에서
원문을 배제할 수 없다.

## 재현과 검수

원문 SHA-256은 통합 평가와 같다. 교정문은 KSL
98de26e084371a773ce19dd760618fb9e59e0fa608bcb7bcb78eaef35679ae6d, KoLLA
e1dbc6017617117273bcfc2700fa5c93bd6dda319a097af1fd4da4406bf30b58이다.
KFIND_FULL_POS_LEXICON은 83dbefd455b04d9e8a00e059f34711ec6e31cfb9dcf4f48a72f27c12654a94d0,
KFIND_ENRICHED_PREDICATES는 c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03,
KFIND_COMPONENT_RESOURCE는 v2.2.0의 790342e9b454f7f408d34f46aace3d2a902e58c9d811036a04c1ece3f89b2a94다.

```sh
cargo build --release --locked --manifest-path tools/morph-compare/runner/Cargo.toml
for input in ksl-{original,corrected}.jsonl kolla-{original,corrected}.jsonl; do
  tools/morph-compare/runner/target/release/morph-benchmark-runner robustness full-pos high-recall "$input" "$input.trace.json" trace
  node docs/benchmarks/assets/ksl-recall.mjs "$input" "$input.trace.json"
done
node docs/benchmarks/assets/ksl-recall.mjs ksl-original.jsonl --blind
```

원문에 `--blind`를 적용하면 해시 순서로 ID, 원문, 질의, 품사만 출력한다.
KSL 404장과 KoLLA 94장을 생성했다. 검수자는 ID별로 적중 여부, 전체 UTF-8 core와
token, 가능한 대안, 교정 근거와 편집 범위를 기록한다. 검수 주체·근거·합의 수준이
확인된 신규 독립 검수는 0건이다.
