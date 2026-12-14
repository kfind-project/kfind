# 통합 검색 실행 비용

[통합 검증](2026-12-14-integration.md)의 개발 기준 fefc53c11과 합본 1f1547d7c를
macOS arm64, Rust 1.97.0 release, Node 26.15.0에서 비교했다. 성분·품사·용언은
[원문 경계 측정](2026-12-14-integrated-recovery.md)과 같은 파일을 썼다.
반복 시험은 새 프로세스로 예열 1회 후 5회 측정했다.

## 학습자 문장과 반복 어절

`recovery-throughput.mjs`에서 양쪽 정책을 동일하게 맞추고 KSL 원문·음성 404쌍을
교차 실행했다. 입력 SHA-256은
`3b43d8292f0a72f4480e039ca87946cb24ceefd8a5e9c0bd173436fff3c5ab37`이다.
표는 중앙값/최소/최대다.

| 정책과 판본 | 초기화 ms | 쌍/s | p95 ms | RSS B |
| --- | --- | --- | --- | --- |
| Fuzzy 기준 | 60.28/60.16/60.42 | 9953/9929/9975 | .254/.251/.255 | 68534272/68468736/68616192 |
| Fuzzy 합본 | 60.58/60.43/61.65 | 10008/9991/10018 | .253/.252/.253 | 68812800/68632576/68911104 |
| Recall 기준 | 60.33/60.09/60.66 | 9897/9886/9911 | .254/.252/.257 | 68550656/68419584/68583424 |
| Recall 합본 | 60.71/60.56/61.12 | 9915/9756/9936 | .255/.252/.257 | 68632576/68435968/68878336 |

| 정책과 판본 | 쌍별 p50/p95/p99 ms | 컴파일 p50/p95/p99 ms | Anchor 일치 | 검증 시도 |
| --- | --- | --- | ---: | ---: |
| Fuzzy 기준 | .0255/.2542/.8367 | .0135/.2122/.6656 | 789 | 273 |
| Fuzzy 합본 | .0256/.2528/.8194 | .0134/.2103/.6605 | 789 | 273 |
| Recall 기준 | .0260/.2538/.8428 | .0134/.2124/.6887 | 790 | 279 |
| Recall 합본 | .0263/.2548/.8259 | .0133/.2109/.6753 | 790 | 281 |

분위수는 각 실행의 관측 분포에서 산출한 값의 중앙값이다. 초기화에는 자원 준비가
포함된다. 처리량 차이는 +0.56%, +0.18%였다. Recall의 추가 검증은 두 번이다.

`recovery-density.mjs`에서 쇼핑배를 1·8·64·512회 반복하고 core와 token을
전수 확인했다. 512회에서 합본 Recall의 Anchor 일치와 검증 요청은 각각 1,024회,
그중 1,020회는 검증을 재사용했다. 컴파일을 뺀 검색 시간 중앙값은 Fuzzy
1.330→1.389ms(+4.5%), Recall 1.316→1.379ms(+4.8%)였다. 구문 검사 병용은
각각 9.614→9.633ms, 9.628→9.693ms였다. 이 입력에서 두 복구 정책 모두
형태 검색 비용이 약 0.06ms 늘었다. 진단 카운터는 별도 trace 실행에서 얻었다.

## CLI

`recall-large.mjs`의 builds에 기준의 `--fuzzy-recall`을 추가했다.
`ko_kaist-ud-test.conllu` SHA-256은
`fd94dc89afb01d1f7f340a46d567e0f27ae6903a70d7b6f650b49f7427f83b97`,
1 GiB 파일은 `2c5d87110ef5cffa4f3e064477d01f79e50fe8dea8234e9b95fe1c5797448516`이다.
`--threads 1 --raw --json --no-pager`에 각 정책과 `n:신발`을 사용했다.
첫 결과와 Peak RSS는 중앙값, 전체는 중앙값/최소/최대다. 두 크기에서
정책별 JSON Lines 해시는 기준·합본의 모든 실행에서 같았다.

| MiB | 정책 | 기준 전체 ms | 합본 전체 ms | 첫 결과 ms | RSS B |
| ---: | --- | --- | --- | --- | --- |
| 100 | Fuzzy | 472/472/487 | 487/474/488 | 49.9→50.7 | 67944448→68403200 |
| 100 | Recall | 473/473/491 | 486/476/494 | 50.4→51.3 | 68042752→68517888 |
| 1024 | Fuzzy | 4308/4236/4322 | 4262/4244/4330 | 50.0→50.1 | 67993600→68354048 |
| 1024 | Recall | 4271/4261/4461 | 4272/4254/4383 | 49.1→48.7 | 68108288→68468736 |

100 MiB 중앙값은 각각 +3.2%, +2.6%, 1 GiB는 −1.1%, +0.03%로 범위가 겹친다.
1 MiB 반복 입력은 첫 줄 `// 바꼈다` 뒤에
`// 바꼈다. **사과**를 먹었다. 일본에 가고 싶은 학생이 숙소가 되네요. 문학 교사이며 영화과 학생입니다.`
줄을 채우고 나머지를 공백과 마지막 개행으로 채웠다. SHA-256은
`0558840594ef555f4208d2b47b7e444048d62f284cc482dd78f5019bb1110ee5`이다.
`--fuzzy-recall v:바뀌다`로 파일(.md, 주석은 .rs)과 stdin을 비교했다.
경로를 뺀 JSON 배열은 각 scope 안에서 동일했다. /usr/bin/time -lp의 0.01초 단위
중앙값은 기준과 합본 및 두 입력 방식에서 Raw 0.11초, Auto 0.17초, Text 0.14초,
Comments 0.12초였다.

## 배포물과 메모리

`cargo build --release --locked -p kfind-cli --bin kfind --features robust,contextual-evidence`,
`scripts/build-npm-package.sh`와 `npm pack --dry-run --json --ignore-scripts`로
비교했다. 릴리스 전 소스에서 생성한 측정용 산출물이다.

| 산출물 | 기준 B | 합본 B |
| --- | ---: | ---: |
| CLI | 15035344 | 15104352 |
| Core WASM | 4030172 | 3988181 |
| npm 압축 | 15019939 | 15019076 |
| npm 해제 | 47626306 | 47586677 |

[문서 내 전달 측정](2026-12-14-postgres-results.md)의 dense 입력에서
합본 WASM의 선형 메모리 크기를 새 프로세스에서 한 번씩 읽었다. 초기 1,900,544 B,
100,001건 직렬화 직후 page 90,701,824 B, visitMatches 3,670,016 B다.
두 결과의 19,433,531 B와 SHA-256이 같다. 버퍼 크기는 살아 있는 객체의 크기와
다를 수 있다. 구조 격자, 사전 조회, 좌표 복원, 병합의 개별 배타 시간은 이 측정에서
합산된 검색 시간에 포함된다.

## 재현 명령

`BASE`와 `CANDIDATE`는 각 판본의 release runner, `B`와 `C`는 각 CLI다.
`RES`에는 lexicon.bin, predicates.enriched.tsv와 morphology-component-compact.kfc를 둔다.

```sh
assets=docs/benchmarks/assets
for policy in exploratory high-recall; do
  # recovery-throughput.mjs의 baseline 정책도 같은 policy로 지정한다.
  scripts/benchmark-run.sh run --name final-cost -- node "$assets/recovery-throughput.mjs" "$BASE" "$CANDIDATE" target/intbase/ksl-original.jsonl "$RES" "$policy"
  for runner in "$BASE" "$CANDIDATE"; do
    scripts/benchmark-run.sh run --name final-density -- node "$assets/recovery-density.mjs" "$runner" "$RES" "$policy"
  done
done
scripts/benchmark-run.sh run --name integrated-large -- node "$assets/recall-large.mjs" "$B" "$C" "$RES" target/corpora/ko_kaist-ud-test.conllu target/large-int.txt
```
