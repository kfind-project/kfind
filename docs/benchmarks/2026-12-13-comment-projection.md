# 코드 구간별 주석 투영

기준 `7490f50ff89ea2d2f328463c8a7ad5a148e97e68`과 후보
`9cee17b0e921433e053ce2408e2f01bb84c08025`에서 주석 렉서와 묶음별
작업 공간 추적을 유지했다. 표준 검색에서 구간 전체에 필요한 첫 문자가 없고
문자 참조로도 만들 수 없으면 범위 배열, 문장과 Markdown 본문, 좌표 대응을
생략한다. 문자 참조, 강조로 분리된 어절과 공간 초과 진단을 단위 검사했다.

macOS 26.6.2 arm64, Rust 1.97.0 release, Node 26.15.0,
[동일 리소스](2026-12-13-structured-large.md)로 새 프로세스에서 예열 1회 뒤
5회 교대했다. count 중앙값과 최대 RSS 중앙값, 별도 JSON 1회 경과 시간이다.

| 입력 | count ms | RSS B | JSON ms | 반환 행 |
| --- | --- | --- | --- | ---: |
| 미적중 100 MiB | 469.93→376.11 (−19.96%) | 65617920→65503232 | 511→423 | 0 |
| 밀집 1 MiB | 240.98→242.05 (+0.44%) | 67567616→67665920 | 330→363 | 23301 |

밀집 JSON 단발은 +9.85%다. 전체 JSON 해시와 종료 상태는 같았다.
`694585e7b`와의 별도 쌍에서 미적중 count 462.28→368.52ms, 밀집
241.63→235.41ms, 밀집 JSON 333→314ms였다.

기준·후보 SHA-256은 `37291db109cf0a0b37f16d124518ff21181e7d784c2234829267c3ac4fc2033d`,
`7d7cf811dbd253ad176a908e9d1ff84599dc6caac71b5894822642caa6d40f2b`다.
100·1 MiB 입력은 `f8091d634b8befc127ff75a310f1458e530a4b94cc7b233517d42685583c409f`,
`e7f57ee1093b689234b3dd932a0af231c3b419a76eda9364454b5ccef94fc002`다.

```sh
cargo build --release --locked -p kfind-cli --features robust,contextual-evidence --bin kfind
for size in 100 1; do
  input="comments-$size.js"
  node docs/benchmarks/assets/make-structured-workload.mjs comments "$((size*1048576))" "$input"
  export KFIND_BENCH_MODES=comments KFIND_BENCH_QUERY=n:빗자루
  if [ "$size" = 1 ]; then export KFIND_BENCH_QUERY=v:걷다; fi
  scripts/benchmark-run.sh run --name comments -- node docs/benchmarks/assets/structured-throughput.mjs "$BASE" "$BIN" "$DATA" "$input"
done
```
