# 모듈 Worker의 배치 전송

기준 76afab9ac에서는 격리 헤더가 없는 Chromium에서 createAsyncKfind가 거절됐다.
c1f8fe1af에서는 Chromium 1248, Firefox 1586, WebKit 2405(Playwright 빌드 번호)의
일반 HTTP와 COOP·COEP 환경 6개 모두 단일 문서와 두 문서 검색, NFD, 취소,
재검색, 소비 중단을 확인했다. macOS 26.6.2 arm64, Node 26.15.0, Playwright 1.66.0,
Vite 8.1.4와 vite-plugin-wasm 3.6.0을 사용했다.

```sh
npm --prefix packages/kfind run build
d=$(mktemp -d)
npm pack --ignore-scripts ./packages/kfind --pack-destination "$d"
cp scripts/fixtures/npm-worker/* "$d/"
cd "$d"
npm install --no-save --ignore-scripts ./kfind-kfind-*.tgz vite@8.1.4 vite-plugin-wasm@3.6.0 playwright@1.66.0
npx playwright install chromium firefox webkit
npx vite build
node worker-probe.mjs
```

1 MiB의 x 뒤에 `가 `를 1,024회 붙인 문서에서 Literal 매처를 재사용했다.
1회 예열 후 5회 측정한 전체 시간 ms의 중앙값과 최소–최대다.

| 브라우저 | message | shared | 차이 |
|---|---|---|---|
| Chromium | 15.80 (14.80–17.30) | 7.57 (6.77–8.84) | +109% |
| Firefox | 18 (16–20) | 6.78 (6.66–7.86) | +165% |
| WebKit | 12 (12–15) | 6.54 (5.70–7.08) | +83% |

message는 배치마다 원문 앞부분을 재검사한다. 두 환경 모두 같은 1,024건을
반환했다. 작은 입력에서 배치 한도 1일 때 최대 86바이트, 취소와 전용 매처를
포함해 Worker 3개를 관찰했다. 전송 방식별 차이이며 이전 판본과의 성능 비교는 아니다.
