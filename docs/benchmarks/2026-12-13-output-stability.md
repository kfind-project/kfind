# 점진 검색의 상세 출력과 입력 수명

macOS 26.6.2 arm64, M1 Max, Rust 1.97.0, Node 26.15.0, wasm-pack 0.15.0에서
[세션 입력과 같은 사전](2026-12-13-session.md)을 사용했다. 비교 대상은 다음과 같다.

| 빌드 | Git | core WASM SHA-256 |
| --- | --- | --- |
| 도입 전 | `79666902c6958fdd0d9d9a69c4ba310b8c4d5dc9` | `707d173956d9a391b092ce9b4cc4a54daf6f4e81cc1752e1a3b1e408a4b9f85b` |
| 기준 | `694585e7b0972bdb27457441140da18d6dc14097` | `d2bb163d2dda82cb1091e646578152fb1ec36e72e50a5d469d43447c6d5303fd` |
| 후보 | `733b21720ad9c11114bbda15d4808d77f7cc5b28` | `9b2f5b8b04437b612256b0cc6543cd95298ebe145079450f1599bbedb2e07cdc` |

## 결과 전달

빌드별 새 프로세스로 1회 예열 후 5회 순서를 교대했다. 1 MiB 입력에서 도입 전과
기준의 경과 시간 중앙값은 Raw 1,112 → 1,146 ms, Auto 1,490 → 1,517 ms였다.
같은 작업의 기준과 후보를 다시 짝지어 측정했다. 쌍별 출력 해시와 종료 상태가 일치했다.
표의 ms와 최대 RSS는 중앙값이다. Comments와 복합 질의는 별도 사전 빌드와 일부 겹쳤다.

| 조건 | 전체 ms | 첫 출력 ms | 최대 RSS MiB |
| --- | ---: | ---: | ---: |
| Raw JSON | 1139 → 934 | 315 → 319 | 301 → 304 |
| Auto JSON | 1482 → 1300 | 359 → 359 | 312 → 314 |
| Text stdin JSON | 1193 → 1013 | 323 → 324 | 312 → 313 |
| Comments JSON | 1303 → 1111 | 315 → 319 | 314 → 315 |
| Text 일반 출력 | 864 → 800 | 322 → 318 | 303 → 302 |
| Raw 희소 | 341 → 342 | 332 → 333 | 219 → 217 |
| Raw 그룹 Fuzzy+Precise 밀집 | 2896 → 2910 | 479 → 481 | 331 → 335 |
| 그룹 Fuzzy+Precise 짧은 입력 | 448 → 448 | 436 → 436 | 219 → 217 |

[단계 측정](assets/session-output-stages.mjs)은 64 KiB씩 17회 입력하고 Worker가
보낸 묶음을 부모가 해시한 뒤 수신 신호를 보낸다. 디코딩은 입력 순회와 세션 밖
시간, 세션은 창 처리·형태 검증·좌표 변환·객체 생성·WASM 호출을 합친 시간이다.
출력은 버퍼 준비·메시지 전송·Atomics 대기를 합한 시간이다. 실제 파이프 쓰기는
위 CLI 측정에 포함한다. 단위는 ms다.

| 입력 | 콜백 | 메시지 | 최대 묶음 B | 디코딩 | 세션 | JSON | 출력 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Raw | 43,690 | 530 | 65,506 | 2.4 → 2.2 | 696 → 481 | 61 → 61 | 61 → 60 |
| Auto | 37,449 | 462 | 65,450 | 2.5 → 2.5 | 1034 → 854 | 59 → 58 | 57 → 58 |

첫 일치는 즉시 보낸다. 이후 출력 묶음은 stdout의 highWaterMark에서 비운다.
문자열을 전송 가능한 바이트 버퍼로 교체한 실험은 Raw 1181 → 1192,
Auto 1469 → 1470, Text 1186 → 1185 ms여서 제외했다. 채택한 경로는
한 push 동안 단일 atom의 직전 질의 위치와 분석 번호·규칙 경로가 같으면
직렬화한 출처 배열 하나를 재사용한다. 일반 출력에서는 JS 일치 객체를 생략한다.
공개 콜백은 호출마다 독립 객체를 받는다. 전체 JSON을 Rust에서 재구현하거나
콜백을 모으면 선택 필드와 취소 경계를 별도로 관리해야 한다. 현재 병목이 줄어든
상태에서 이 두 방식의 추가 이득은 측정하지 않았다.

## 수명과 실패

Rust는 누적 UTF-8 위치와 입력 창 초과를 검사한다. WASM은 창 안 인덱스와 누적
UTF-16 위치를 분리한다. 32비트 경계를 넘는 줄·열, 겹치는 범위의 역방향 좌표,
64비트 UTF-8 초과는 합성 상태로 검사했다. 예외가 발생한 콜백과 다른 세션,
EOF 재호출, 잘못된 임시 경로, 출력 파이프 종료와 늦은 입력 오류를 대조했다.
3 GiB UTF-16LE stdin은 첫 출력 424 ms, 전체 16.70초, 최대 RSS 371,539,968 B였다.
단발 관측이며 도입 전에는 문자열 길이 오류로 종료했다.

Markdown은 참조를 수집한 후 표시 영역의 링크 조회가 있을 때만 파서를 만든다.
한 창 안에서는 같은 색인을 쓴다. 참조 정의의 파서 비용은 16 MiB 예산으로
검사하며 세션의 입력 창과 별도다. 조회가 필요한 다음 창은 색인을 다시 만든다.
임시 저장소는 미확정 구간 크기에 비례한다. POSIX는 열어 둔 파일 이름을 제거한
뒤 같은 핸들로 두 번 읽는다. Worker 종료와 SIGINT에서 경로가 남지 않았다.
Windows는 닫은 뒤 삭제하므로 강제 종료 시 파일이 남을 수 있다. 실제 디스크
고갈과 임시 파일 생성 직후 이름을 지우기 전의 강제 종료는 검증하지 않았다.

기존 Raw 제외 17건은 도구의 감탄사 2행과 완성된 질의식 15행이었다.
지원하는 품사를 매핑하고 질의식을 그대로 컴파일했다. 컴파일 실패는 검사 오류로
전달한다. 1,097개 질의의 분할 조건 22,048건에서 차이가 없었다.

## 재현

각 리비전에서 별도 `CARGO_TARGET_DIR`로 `scripts/build-npm-package.sh`를 실행한다.
`OLD`, `BASE`, `NEXT`는 각 빌드의 packages/kfind 절대 경로다.

```sh
driver=docs/benchmarks/assets/npm-morph-output-worker.mjs
scripts/benchmark-run.sh run --name dense-baseline -- node "$driver" "$OLD/bin/kfind.js" "$BASE/bin/kfind.js" 5 dense-raw-file dense-auto-file
scripts/benchmark-run.sh run --name reuse -- node "$driver" "$BASE/bin/kfind.js" "$NEXT/bin/kfind.js" 5 dense-raw-file dense-auto-file dense-text-stdin dense-text-records grouped-advanced sparse-file pipe-cancel comments-json mixed-json
for scope in raw auto; do
  for pkg in "$BASE" "$NEXT"; do
    scripts/benchmark-run.sh run --name stages -- node docs/benchmarks/assets/session-output-stages.mjs "$pkg" "$scope"
  done
done
node docs/benchmarks/assets/session-interrupt.mjs
node docs/benchmarks/assets/npm-raw-line-parity.mjs "$NEXT/node.js" session
scripts/benchmark-run.sh run --name utf16 -- node docs/benchmarks/assets/npm-morph-stdin-decode.mjs "$OLD/bin/kfind.js" "$NEXT/bin/kfind.js" 3072 0 utf-16le stdin
```
