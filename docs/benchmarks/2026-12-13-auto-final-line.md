# Auto의 마지막 줄과 복구 좌표

Auto에서 여러 줄 문서의 마지막 줄만 남았을 때, 세션이 그 입력 창을 단일 줄 문서로
판정했다. 문장별 표현 검색을 생략해 원문 검색에서 반환하는 긴 일치만 남았다.
앞선 줄이 있었다는 정보를 Native와 Rust 세션이 모두 전달하도록 수정했다.

`(길|산) 걷다`와 `산을 걸엇다. 길을 걸었다.`의 단일 줄 결과는 UTF-16 기준
0..14다. 앞 문단이 있으면 8..14도 포함하고 Fuzzy는 0..6을 추가한다.
수정 전 64 KiB 경계에서 앞 문단이 끝나면 두 범위가 누락됐다. Native의
단일 줄, 짧은 접두부, 65,536바이트 접두부를 대조하고 JS의 LF·CRLF,
줄 주석 뒤, Fuzzy 사용 여부를 교차했다.

## 비교 입력

기준은 `99bef712c6330ae62f24c2a04e4884c888e45d0d`에
조사 복구 `79ea0255e7b54694acb17b180ac39ed7dc5114ec`을 병합한 제품이다.
후보는 `eedcdb9324b18f36d67543bb8351c11a29cd2105`의 앞선 줄 정보 전달을
추가했다. Native CLI의 신규 통합 테스트는 측정 뒤에 추가했다.
두 빌드를 각각 다른 디렉터리에 고정했다.
기준·후보의 crates 트리 SHA는 `af21f4af6107f61d368b3f760b9e3fe90f714c75`,
`97a3564d67a04fe3a773e4b316f1e203d31b41e3`이다. 두 트리의 차이는
structured/scope.rs, input/structured.rs, kfind/src/session.rs 세 파일이다.
빌드 환경과 입력 자료는 [세션 비교](2026-12-13-session.md)를 따른다.

| 산출물 | 기준 SHA-256 | 후보 SHA-256 |
| --- | --- | --- |
| Native | `bf1b49258419d07e162512c5e87c304bfd1c9c6672f02f275e8851d3e90a3be3` | `5e629840550eb03a149028a9c396aa26b6b3f47af855f9db07c83a6b51f85fe1` |
| WASM | `3b5e1fb456aff53918bddc44b4197bc5ccecf3cdc09bd286ee24927ba5ffba90` | `7cfaee2ddb7e94736f2ce4ba061799d10a1ccf6fd9a131759e41ac1807645eda` |

[Native SDK 도구](assets/session-sdk.rs)는 같은 입력을 바이트 간격 1·7·31·127·4093에서
다음 UTF-8 문자 경계까지 읽는다. [WASM 도구](assets/session-recovery.mjs)는
시드 20261213에서 합동 생성기로 1–256 UTF-16 단위를 선택하고 서로게이트 쌍을 보존한다.
각각 6개 질의와 Fuzzy·Fuzzy+Precise, Raw·Text·Auto를 교차한다.
NFC·NFD, 강조, 주석, 줄 넘김, 정상·오류 표기를 섞었다.
Native 180조건, WASM 288조건에서 각 메모리 내 검색과 점진 검색이 일치했다.
두 환경 사이에는 1,086개 일치의 전체·core·token 범위와 복구 규칙, 비용, 교정문,
원문 편집 위치, 순서를 대조했다. WASM은 전체 객체와 완료 상태도 비교했다.

## 출력 비용

1 MiB의 밀집 JSON을 예열 1회 후 5회 교대로 측정했다. 빌드 부하가 있는 첫 측정에서
Auto 파일 중앙값은 2,246 → 3,167 ms(+41.0%), Text stdin은 1,724 → 1,427 ms(−17.2%)였다.
CPU 시간을 분리한 재측정은 아래와 같다. 모든 출력 해시와 종료 상태가 일치했다.
Auto의 경과 시간 분산이 크므로 안정적인 속도 변화는 판단하기 어렵다.

| 조건 | 첫 출력 ms | 전체 ms 중앙값 [최소, 최대] | CPU 초 | 최대 RSS MiB |
| --- | ---: | --- | ---: | ---: |
| Auto 파일 | 376 → 441 | 1653 [1545,2395] → 1614 [1548,3850] | 2.30 → 2.34 | 312.8 → 313.4 |
| Text stdin | 333 → 334 | 1251 [1239,1364] → 1234 [1219,1281] | 1.91 → 1.94 | 312.2 → 310.9 |

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo build --release --locked -p kfind-cli --features contextual-evidence --bin kfind
cargo build --release --locked -p kfind --features robust,contextual-evidence
rustc --edition 2024 -O -L dependency=target/release/deps --extern kfind=target/release/libkfind.rlib docs/benchmarks/assets/session-sdk.rs -o target/session-sdk
scripts/build-npm-package.sh
node docs/benchmarks/assets/session-recovery.mjs target/session-sdk "$DATA" packages/kfind/node.js
scripts/benchmark-run.sh run --name auto-tail -- node docs/benchmarks/assets/npm-morph-output-worker.mjs "$BASE" "$PWD/packages/kfind/bin/kfind.js" 5 dense-auto-file dense-text-stdin
```

## 통합 후보의 대용량 입력

위 후보에서 직전 main `79666902c6958fdd0d9d9a69c4ba310b8c4d5dc9`과
Raw 형태 검색을 한 번씩 실행했다. [입력과 결과 해시](assets/2026-12-13-session-sizes.jsonl)는
16·256 MiB stdin에서 일치했다. 기준의 1 GiB 이상은 모두 문자열 크기 오류로
종료했고 후보는 모든 입력에서 종료 코드 0을 반환했다. 파일 JSON에는 임시 경로가 들어간다.

| UTF-16LE 입력 | 후보 첫 출력 ms | 후보 전체 ms | 기준 → 후보 최대 RSS B |
| --- | ---: | ---: | ---: |
| 16 MiB stdin | 327 | 597 | 335429632 → 262258688 |
| 256 MiB stdin | 325 | 1740 | 1402568704 → 319389696 |
| 1 GiB 파일 | 340 | 6071 | 2374975488 → 303464448 |
| 1 GiB stdin | 316 | 5756 | 1522384896 → 323780608 |
| 2 GiB stdin | 316 | 11559 | 2753265664 → 369950720 |

```sh
for mib in 16 256 1024 2048; do
  mode=stdin
  if [ "$mib" = 1024 ]; then mode=both; fi
  scripts/benchmark-run.sh run --name session-sizes -- node docs/benchmarks/assets/npm-morph-stdin-decode.mjs "$START_CLI" "$PWD/packages/kfind/bin/kfind.js" "$mib" 0 utf-16le "$mode"
done
```
