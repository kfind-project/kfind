# 공개 SDK의 관계 검색

macOS arm64, Node 26.15.0, Rust 1.97.0, 821e42665의 배포 자료로
[GSD 평가](2026-12-14-gsd-dependencies.md)의 4,230쌍을 정책별로 실행했다.
정답 포함 SHA-256은 `42916dc560f0f3c670ee6896f588f28ea530efe1973a2f6737058c711c30a87c`이다.
독립 검수와 계약 보정은 각각 0건이다. 미완료도 원래 분모에 포함했다.

| 정책 | 집계 | TP/FP/TN/FN | Precision/Recall/F1 (%) |
| --- | --- | --- | --- |
| Confirmed | raw 및 contract-adjusted | 1240/78/2658/254 | 94.08/83.00/88.19 |
| Possible | raw 및 contract-adjusted | 1415/1135/1601/79 | 55.49/94.71/69.98 |

각 정책에서 양성 141쌍, 음성 188쌍에 검증 한도가 나타났다. Confirmed는
한도에 도달한 영역의 반환을 보류한다. Possible은 미판정인 결과와 사유를 제공한다.

```sh
gh api repos/UniversalDependencies/UD_Korean-GSD/git/blobs/4f5613abfa92e52f6224c39d4d7fcb20699ee386 -H 'Accept: application/vnd.github.raw+json' | node docs/benchmarks/assets/gsd-dependencies.mjs sdk
```

## 브라우저

두 npm 압축본을 설치하고 Chrome 158.0.8127.108에서 Vite 8.1.4와
vite-plugin-wasm 3.6.0으로 검증했다. 개발 서버에서 `@kfind/kfind`를
`optimizeDeps.exclude`에 넣고 Contextual은 기본 최적화 대상으로 두었다.
production 빌드는 ES 모듈 Worker를 사용했다. COOP same-origin과 COEP
require-corp 환경에서 주제 미판정 1건, Document 1건, 두 입력 배치 2건,
문자열 스트림 2건과 Literal 1만 건을 확인했다. 대량 결과는 배치당 최대 50건,
5,500바이트였다. AbortSignal로 방문을 중단하고 Worker 종료를 관측했다.
비격리 환경에서 compileAsync와 createAsyncKfind가 SharedArrayBuffer 오류를 반환했다.
