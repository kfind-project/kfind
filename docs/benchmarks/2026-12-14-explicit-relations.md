# 명시적 관계와 같은 문장 안의 경쟁

macOS 26.6.2 arm64, Node 26.15.0, Rust 1.97.0에서 5e62fbf7b를 사용했다.
원문과 정답은 개발용 합성 자료다. 독립 검수와 계약 보정은 각각 0건이다.
모든 행에서 raw와 contract-adjusted 수치가 같다.

```sh
cargo build --release --locked -p kfind-cli --features contextual-evidence,robust --bin kfind-contextual-evidence
set -- target/release/kfind-contextual-evidence target/full-pos-resource/lexicon.bin target/component-resource/morphology-component-compact.kfc data/frames/krdict.kfpf
node scripts/benchmark-phrase-syntax.mjs --relations "$@"
node scripts/benchmark-explicit-relations.mjs "$@"
```

### 기존 520건

입력 SHA-256은 `4e07ccccd26a6dc968ec2ef76b757529b5c1ed48960b865ba519872046dfc713`이다.
[기존 진단](2026-12-14-phrase-syntax.md)의 120/260과 명시적 질의의 180/260은
각각 46.15%, 69.23%다. 명시적 질의는 관계 종류를 추가로 제공받는다.
명사구·생략 구어·인용 120건은 지원 질의가 없어 아래 실행 지표에서 제외했다.
전체 양성 중 확인율의 분모에는 이 세 범주의 양성 60건도 포함했다.

| 확인 모드 | 집계 | TP/FP/TN/FN | Precision/Recall/F1 (%) |
| --- | --- | --- | --- |
| 주어·조건절·관형절 내부·관형 수식·주제 부정·병렬·부사·목적어·세 성분 각각 | raw 및 contract-adjusted | 20/0/20/0 | 100/100/100 |
| 보조용언 | raw 및 contract-adjusted | 0/0/20/20 | 분모 0/0/0 |
| 실행 400건 | raw 및 contract-adjusted | 180/0/200/20 | 100/90/94.74 |

### 같은 문장의 양성 500건과 음성 500건

입력 SHA-256은 `c00e3d86b474bfb8489624f70e082777a7b1e05cde399e23397ee34eb4069d16`이다.
주격·주제·관형 수식·목적격·부사 수식 각각 10개 어휘와 10개 시간 표현을 결합했다.
문장·질의 쌍의 반환 여부를 채점했다. 같은 틀을 반복하므로 자연 원문으로 일반화하기 어렵다.

| 모드 | 집계 | TP/FP/TN/FN | Precision/Recall/F1 (%) |
| --- | --- | --- | --- |
| 확인, 관계별 | raw 및 contract-adjusted | 100/0/100/0 | 100/100/100 |
| 가능, 관계별 | raw 및 contract-adjusted | 100/100/0/0 | 50/100/66.67 |
| 확인, 전체 | raw 및 contract-adjusted | 500/0/500/0 | 100/100/100 |
| 가능, 전체 | raw 및 contract-adjusted | 500/500/0/0 | 50/100/66.67 |

음성 500건은 모두 미판정이다. 가능 모드는 이 후보를 보존한다.
제보 문장에서도 주제와 뒤 관형절의 관계는 미판정이다. NFC에서 가능 모드는
7..26을 반환하며 확인 모드는 제외한다. NFD에서도 판정이 같다.
