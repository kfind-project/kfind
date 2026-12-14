# 일반 파일의 바이너리 판정 범위

macOS 26.6.2 arm64, Rust 1.97.0, Node 26.15.0에서 v2.2.0
16b2c3ee3과 68155ef15를 비교했다. 각 작업 트리에서
`cargo build --release --locked -p kfind-cli`와 `scripts/build-npm-package.sh`로
빌드했다. 두 Core WASM의 SHA-256은
`31748b9c701371916726fe9aa2bc19d635ad1b03a818a3e874ab3f07aceb412b`다.
입력은 기준선의 specs 디렉터리다. Git 트리 해시는
`88488c6f668577ee61d4c8f8d3b5497caa515795`다.

`target/release/kfind`와 `node packages/kfind/bin/kfind.js`에 각각
`--literal --encoding utf-8 SearchMatcher ../v23-base/specs`를 전달했다.
Node에서 performance.now로 spawnSync 호출 전후를 측정했다. 각 쌍의 실행 순서를
번갈아 바꾸고 1회 예열 후 11회 측정했다. 같은 CLI의 표준 출력과 종료 코드가 일치했다.

| CLI | 기준 ms 중앙/최소/최대 | 후보 ms 중앙/최소/최대 | 중앙값 변화 |
| --- | --- | --- | --- |
| Native | 11.38/8.21/13.58 | 9.84/8.15/14.55 | −13.53% |
| npm | 110.94/109.40/118.12 | 110.90/110.00/121.40 | −0.04% |

두 CLI 모두 측정 범위가 겹친다. Native 실행 파일은 15,351,488바이트에서
15,352,176바이트로 늘었다. 각 구현의 분할 읽기 검사에서는 513바이트 입력의
512번째와 513번째 바이트에 각각 NUL을 놓고 읽기 크기 1~513을 모두 확인했다.
