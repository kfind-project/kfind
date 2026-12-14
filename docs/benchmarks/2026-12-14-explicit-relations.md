# 명시적 관계와 같은 문장 안의 경쟁

macOS 26.6.2 arm64, Node 26.15.0, Rust 1.97.0에서 6a6c33d94를 사용했다.
원문과 정답은 개발용 합성 자료다. 독립 검수와 계약 보정은 각각 0건이다.
모든 행에서 raw와 contract-adjusted 수치가 같다.

```sh
cargo build --release --locked -p kfind-cli --features contextual-evidence,robust --bin kfind-contextual-evidence
set -- target/release/kfind-contextual-evidence target/full-pos-resource/lexicon.bin target/component-resource/morphology-component-compact.kfc data/frames/krdict.kfpf
node scripts/benchmark-phrase-syntax.mjs --relations "$@"
node scripts/benchmark-explicit-relations.mjs "$@"
node scripts/test-explicit-relations.mjs "$@"
```

### 기존 520건

입력 SHA-256은 `4e07ccccd26a6dc968ec2ef76b757529b5c1ed48960b865ba519872046dfc713`이다.
[기존 진단](2026-12-14-phrase-syntax.md)의 120/260과 명시적 질의의 200/260은
각각 46.15%, 76.92%다. 명시적 질의는 관계 종류를 추가로 제공받는다.
명사구·생략 구어·인용 120건은 지원 질의가 없어 아래 실행 지표에서 제외했다.
전체 양성 중 확인율의 분모에는 이 세 범주의 양성 60건도 포함했다.

| 확인 모드 | 집계 | TP/FP/TN/FN | Precision/Recall/F1 (%) |
| --- | --- | --- | --- |
| 주어·조건절·관형절 내부·관형 수식·주제 부정·병렬·부사·목적어·세 성분 각각 | raw 및 contract-adjusted | 20/0/20/0 | 100/100/100 |
| 보조용언 | raw 및 contract-adjusted | 20/0/20/0 | 100/100/100 |
| 실행 400건 | raw 및 contract-adjusted | 200/0/200/0 | 100/100/100 |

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

### 진단 명령 실행 비용

각 트리에서 위 release 명령으로 빌드했다. v23-base는 16b2c3ee3,
v23-worker-base는 c1075ea28이다. kfind-v23에는 두 기준선과 동일한
배포 사전을 준비했다. 각 실행은 새 프로세스의 초기화, 질의 1,000회 준비와
검증, JSON 출력을 포함한다. 첫 회 예열 후 5회의 중앙값과 최소·최대다.

```sh
node -e 'const {spawnSync}=require("node:child_process"),{createHash}=require("node:crypto");for(let i=0;i<6;i++)for(const d of ["../v23-base","../v23-worker-base",".","relation"]){const deps=d==="relation"?{links:[[0,1,"subject"]],include_undetermined:false,workspace:1048576,steps:100000}:undefined;const input=Array.from({length:1000},(_,id)=>JSON.stringify({id:String(id),query:"n:평가 v:마감되다",text:id%2?"평가가 마감되었다.":"평가가 끝났고 신청이 마감되었다.",dependencies:deps})+"\n").join("");const s=performance.now();const r=spawnSync((deps?".":d)+"/target/release/kfind-contextual-evidence",process.argv.slice(1),{input,maxBuffer:16000000});if(r.status)throw Error(r.stderr);console.log(d,(performance.now()-s).toFixed(2),createHash("sha256").update(r.stdout).digest("hex"))}' ../kfind-v23/target/full-pos-resource/lexicon.bin ../kfind-v23/target/component-resource/morphology-component-compact.kfc data/frames/krdict.kfpf
```

| 질의 | 중앙값 ms | 최소 ms | 최대 ms |
| --- | --- | --- | --- |
| 위치 진단 v2.2.0 | 228.91 | 188.33 | 254.00 |
| 위치 진단 main | 207.89 | 191.46 | 259.29 |
| 위치 진단 후보 | 215.62 | 185.86 | 296.77 |
| 명시적 주어 관계 후보 | 200.22 | 180.23 | 215.79 |

위치 진단은 main 대비 3.72% 증가했다. 세 위치 진단의 전체 출력 SHA-256은
`888d3571137aa9687106b1c49d109e17d9d2eeddc97b7f384af8d8ebda0d1750`이다.
명시적 질의는 출력 필드와 반환 수가 다르므로 처리 속도 비교에서 분리한다.
