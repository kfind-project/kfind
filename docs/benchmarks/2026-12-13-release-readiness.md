# 출시 후보의 실행 및 배포 점검

기준 main `4ddcd3d3066c29d255e7ee6593bde80508fd79f9`에서 [점진 입력](2026-12-13-replay-lifetime.md)과
[공백 복구](2026-12-13-bonikka.md)를 변경했다. 이전 검색 개선의 세션·출력·형태·색인·
리소스 경로를 중심으로 코드를 검토했다. 실제 배포 게시와 서명은 검사 대상에서 제외했다.

## 판정

- 출시 차단 1건을 수정했다. Windows에서 임시 원문 삭제가 정상적인 제어 흐름의
  종료 처리에 의존했다. 첫 쓰기에 앞서 삭제를 요청한다. [Windows와 Ubuntu 검사](https://github.com/kfind-project/kfind/actions/runs/49105002008)에서
  정상 종료, 디코더·소비자 예외, Worker 취소와 자식 프로세스 종료 후 남은 파일은 없었다.
  삭제 요청에 앞서 프로세스가 종료되면 빈 파일이 남을 수 있다. 전원 차단과 네트워크
  파일 시스템의 수명 보장은 검증하지 않았다.
- 출시 전 개선으로 `-다(가) 보니까`의 누락과 설치 안내를 수정했다.
  원문이 정상 어휘인 경우의 경쟁 기준과 인덱스 후보 계약은 유지했다.
  의존성 권고는 아래와 같이 구분했다.
- [출시 이후 과제](../decisions/2026-12-13-post-release.md)에는 형태 판정과
  평가·실행 개선의 대안과 완료 기준을 기록했다.

## 검증한 빌드

로컬 빌드 `b8b6fadf236b5dba0196a2235a84af52b01bb36f`와 최신 main에 맞춘
`2a4a26f4e355891a389a1b7770b0cc6d6580e6c1`의 전체 트리가 같다.
[기준 산출물](2026-12-13-search-stability.md#실행-계약-대조)과 분리해
`target/b8b6fadf236b5dba0196a2235a84af52b01bb36f`에서 빌드했다.
전체 테스트 경로는 `target/release-tests`, npm 빌드는 위 경로의 `npm`이다.
macOS 26.6.2 arm64, Rust 1.97.0, Node 26.15.0, pnpm 10.33.0을 사용했다.

| 대상 | SHA-256 |
| --- | --- |
| CLI contextual-evidence | `d5c29890b437a63abee77de0fa31c398b3515ed75837a649d9624fc1f3afb9ef` |
| Native 세션 비교 실행기 | `6a84bed4862ec45d4582a43925c81fb92ed18409200c91ee6e14e1a603236c79` |
| Core npm 설치 압축 파일 | `1dd326df43d92edd9b726c2ed89f30ee8b534a711f597133e9c8d5dda869c73c` |
| Core WASM과 압축 내부 파일 | `13883974cd365b4f2c8e7c5d41027d4342d1a2038d0cd83cad057e4bbc9b8413` |
| Full POS | `83dbefd455b04d9e8a00e059f34711ec6e31cfb9dcf4f48a72f27c12654a94d0` |
| Compact | `fb094e7244de83f88f76c1fa9e58491866048bb9d91c1ec6e1663c5c1e5bf1e4` |
| 문형 | `3416d1f17761dc0d8a5c8215dc0890257553b73abcefbd5af3959173f13b4e83` |
| 보강 용언 | `c4e0a5923dcae8e6980a9d9c88413e173d22969e5b7ead5fd07fb73cdf653a03` |

[Linux CI](https://github.com/kfind-project/kfind/actions/runs/49106679145)의
`f5a18114e778cfff753688a9b6082a70843e2ee3`에서 Core만 설치한 경우,
Contextual만 설치한 경우와 두 패키지를 함께 설치한 경우를 검사했다.
TypeScript의 소유권 검사와 Vite SPA·SSR 빌드를 통과했다.
`gh api repos/kfind-project/kfind/actions/artifacts/16673451452/zip`으로 받은
ZIP의 SHA-256은 Actions가 제공한
`5fa442d453386f102c23f3cabced2352d31fe2497c581202bc113b8c7c388c0e`와 같았다.
내부의 Contextual tgz는 `6f73d2096163bc91030c675e9f46ddaf44a6d41411974d61272e75be0ad2a8a4`,
WASM은 `e0d260dfaa1a6b6c4bcf17645e3712d1b33aa24d08319ce9d6d71726760d99e0`이다.
동봉한 문형 데이터의 해시는 위 표와 같았다. CI 보존 기간이 지난 뒤에는
`scripts/check-contextual-package.sh`로 다시 생성할 수 있다.

[실행 명령](2026-12-13-search-stability.md#실행-계약-대조)의 테스트 경로를
위와 같이 지정했다. 워크스페이스 1001개, SQLite 12개, 전체 기능 207개,
Python 98개가 통과했다. 구성 간 중복이 있다. Raw 1097개 질의의
22048개 분할에서 차이가 없었다. 정책 14개 × 인코딩 4개 × 범위 3개 ×
파일·stdin 336개가 일치했다. 청크는 10개 표본 × 정밀 판정 유무 ×
범위 3개 × 분할 8개로 480개다. 일반·복합 질의와 NFC·NFD에 대해
메모리·세션 결과, Native와 WASM의 원문 좌표와 복구 근거를 대조했다.
과거 13236개 실행 조건의 원본은 확인하지 못해 현재 생성기를 사용했다.

[1 GiB 원문](2026-12-13-session.md)은 세 범위에서 Native와 npm의 전체 core·token과
규칙 순서가 일치했다. Auto·Raw 각 6603건, Text 6446건으로 기존 해시를 유지했다.
자동 인코딩과 명시 인코딩, 출력 파이프 종료, 늦은 디코딩 오류·NUL,
독립 세션과 예외 후 재호출은 `scripts/check-npm-package.sh`의 검사를 사용했다.
임시 저장소는 macOS와 Linux에서 생성 권한 오류, Linux에서 64 KiB tmpfs 쓰기
실패를 검사했다. Literal과 형태 검색 모두 종료 코드 2, stderr 진단,
다음 파일의 정상 JSON 한 건을 확인했다.

## 큰 입력의 경계

임시 파일 변경 후 `7a311a9c0ec6c0e7616c5e434786a9e5577d2604`와 같은 CLI 코드에서
UTF-8 ASCII 4 GiB 뒤에 한글 한 어절을 보냈다. UTF-16 4294967296..4294967299,
4194305행 1열을 반환했다. 한 번의 관측에서 22.07초와 최대 RSS 293339136 B였다.
장시간 상시 운용의 누수 여부는 이 결과로 추정할 수 없다.

Markdown 참조가 뒤에 나오는 260개 구간에서 정의 1만 개의 마지막 항목을 참조했다.
260개 시작 위치가 모두 일치했다. 10만 개는 `reference parser exceeds workspace`와
코드 2로 중단했다. 파서 예산은 16 MiB이며 처리 가능한 정의 수는 입력마다 다르다.

```sh
cli=packages/kfind/bin/kfind.js
node -e 'const b=Buffer.from(("x".repeat(1023)+"\n").repeat(1024));let n=4096;function send(){while(n-- >0)if(!process.stdout.write(b))return process.stdout.once("drain",send);process.stdout.end("걸었다.\n")}send()' | /usr/bin/time -l node "$cli" --raw --encoding utf-8 --json v:걷다 -
node -e 'let plain=("a".repeat(1022)+"\n\n").repeat(64);for(let j=0;j<260;j++)process.stdout.write("[걸][id9999]었다.\n\n"+plain);for(let j=0;j<10000;j++)process.stdout.write("[id"+j+"]: /ref\n")' | /usr/bin/time -l node "$cli" --text --json v:걷다 - | node -e 'let a=require("fs").readFileSync(0,"utf8").trim().split("\n").map(JSON.parse);console.log(a.length,a[0]?.start,a.at(-1)?.start);require("assert").equal(a.length,260);a.forEach((x,i)=>require("assert").equal(x.start,1+i*(65536+"[걸][id9999]었다.\n\n".length)))'
node -e 'let plain=("a".repeat(1022)+"\n\n").repeat(64);for(let j=0;j<260;j++)process.stdout.write("[걸][id99999]었다.\n\n"+plain);for(let j=0;j<100000;j++)process.stdout.write("[id"+j+"]: /ref\n")' | node "$cli" --text --json v:걷다 -
node docs/benchmarks/assets/session-document.mjs "$native" "$DATA" "$cli" "$WIKI1G"
```

## 성능 판단

- [ㅂ 불규칙](2026-12-13-fuzzy-source.md)은 합성 자료의 검증 676→750회,
  반환 86→160건과 처리량 −6.15%가 함께 나타났다. 추가 검증을 없애면 새로
  회수한 범위의 근거도 사라진다.
- [밀집 주석](2026-12-13-comment-projection.md) count +0.44%는 미적중 구간
  생략의 이득이 작다. [1 GiB 저적중 고정 문자열](2026-12-13-search-stability.md#고정-문자열)은
  52/36 ms로 ripgrep 대비 1.44배다. 목표 1.25배를 넘는다.
- [대형 Precise와 WASM](2026-12-13-structured-large.md)의 검증 한도와 표현 한도는
  별도로 보고한다. 세션의 참조 색인은 파서가 빌린 레이블을 사용한다. 창을 넘어
  공유하려면 레이블 소유 방식과 Unicode 비교를 함께 검토해야 한다.
  이번에는 입력 수명과 한 가지 공백 복구만 변경해 외부 분석기와 SQL의 기존 측정을 사용했다.

## 패키지와 자료

`--check-data`로 Full POS 632617개와 Compact 773356개를 확인했다.
Core 독립 설치, TypeScript 선언과 Vite 8.1.4 소비자가 통과했고
37321433 B의 성분 자료를 제공했다. [라이선스](../../LICENSES.md)와
[원천](../../data/SOURCES.toml), 패키지의 mecab-ko-dic Apache-2.0 고지,
국립국어원 유래 자료와 문형의 CC BY-SA 2.0 KR 고지를 확인했다.
고정 문형을 검증하고 man page, 셸 완성 세 종류와 에이전트 skill을 생성했다.
아래 배포 검사에서 기존 검토표를 유지했고 릴리스 도구 22개가 통과했다.

```sh
scripts/build-predicate-frames.sh --frozen "$CARGO_TARGET_DIR/audit/frames"
cargo run --release --locked -p kfind-testkit --bin verify-gold -- "$DATA/lexicon.bin" "$DATA/morphology-component-compact.kfc" --reviewed-differences docs/benchmarks/2026-12-01-competition-proof-residual.tsv
cargo run --release --locked -p kfind-cli --features distribution-assets --bin kfind-generate-assets -- "$CARGO_TARGET_DIR/audit/assets"
python3 -m unittest discover --start-directory tools/release
```

## 의존성 권고

2026-12-13 조회 결과다. 버전 변경은 별도 검토가 필요하다.

- `pnpm --dir packages/kfind audit --prod`에는 알려진 취약점이 없었다.
  `pnpm --dir site audit --prod`에는 React Router 8.2.0 권고 7건(높음 4, 중간 3)이 있었다.
  사이트는 정적 사전 렌더링과 Pages Functions를 사용한다. RSC·SSR과 서버 액션,
  신뢰하지 않는 직렬화 데이터나 리디렉션 경로를 처리하는 조건은 확인하지 못했다.
  [브라우저 경로 판정 비용](https://github.com/advisories/GHSA-x8j4-g9rr-8j87)은
  남은 위험이다. 사이트 의존성 갱신을 권장한다.
- `pnpm --dir site audit`의 개발 도구 포함 권고 62건에는
  [Storybook 미리보기](https://github.com/advisories/GHSA-f2ph-cmg5-wxc8)와
  [Windows 배치 실행](https://github.com/advisories/GHSA-ghv9-86vm-4v8m) 관련 심각 등급 2건이 있다.
  개발 도구 및 빌드 환경과 검색 패키지의 의존성을 구분했다.
- `git ls-files '*Cargo.lock'`의 여섯 파일에서 registry 패키지 이름·버전 쌍을 중복 제거해
  [OSV](https://api.osv.dev/v1/querybatch)의 crates.io로 323쌍을 조회했다.
  CLI의 serde_json 기능은 default와 std다. [RawValue](https://rustsec.org/advisories/RUSTSEC-2026-0649.html),
  [중첩 파싱](https://rustsec.org/advisories/RUSTSEC-2026-0650.html),
  [bool 키](https://rustsec.org/advisories/RUSTSEC-2026-0659.html)와
  [rustix의 확장 속성 호출](https://rustsec.org/advisories/RUSTSEC-2026-0486.html)에 해당하는
  제품 사용 경로를 찾지 못했다. [url](https://rustsec.org/advisories/RUSTSEC-2026-0592.html)과
  [unsafe-libyaml](https://rustsec.org/advisories/RUSTSEC-2024-0449.html)은
  `cargo tree --locked -p kfind-cli -e normal`에 포함되지 않았다.
  저장소의 Dependabot 경고 API는 403으로 조회하지 못했다.
