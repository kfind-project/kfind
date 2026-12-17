# 후보 판정과 원문 대조

4cafe3a76과 8c6363df2를 같은 release 설정으로 빌드했다. 원문 세 묶음의 각 1,121질의에서
종료 코드와 표준 출력 전체, 표준 오류가 일치했다. 기술 8,057범위, 사전 7,244범위,
국회 117,216범위에서 규칙 경로와 대안까지 동일했고 partial은 0개였다.
기존 판정 6,000행의 원문 해시와 잔존 여부를 확인해 같은 시작점의 근거를 덧붙였다.

```sh
cargo build --release --locked -p kfind-cli -p kfind-capi
python3 tools/morph-compare/predicates/grammar/compare_origins.py target/p0/kfind target/release/kfind "$AUDIT/target" target/policy-audit
node scripts/benchmark-origin-output.mjs target/p0/kfind target/release/kfind
cargo build --release --locked -p kfind-cli --features structured-profile --example candidate_trace
bash scripts/check-candidate-trace.sh target/release/examples/candidate_trace "$AUDIT/target/pred-data"
```

측정 환경과 입력은 [원형 출력](2026-12-17-origin-output.md)과 같다. 예열 후 21회 교대 실행했다.
일반 중앙값은 12.463 → 12.365ms(−0.79%), count는 10.334 → 10.194ms(−1.35%),
JSON은 12.573 → 12.445ms(−1.02%)였다. 각 출력 바이트 수는 같았다.

## 진단 해석

candidate_trace는 자료 디렉터리, 단일 질의, 원문, 앵커 시작 바이트, 최대 기록 수를 받는다.
앵커별 프로그램을 재실행해 생성, 정책 통과, 경쟁 판정과 최종 범위·출처 포함 여부를 기록한다.
경쟁 판정 전 단락은 not-run, 진입 후 근거 부족은 Unresolved다. 최초 위반에서 멈추며
나머지 제약은 검사하지 않는다. 한도 뒤에 프로그램이 남으면 truncated=true다.

Smart에서 앞선 생성과 품사·접속·인용 경계를 통과한 후보는 다음 순서로 검사한다.

1. 어미와 의존 명사, 수량 구문은 소비 구간과 주변 어절 및 앞 관형절을 확인한다.
2. 잘린 파생어와 조사, 명령형과 내부 접속은 어간, 앞 논항, 어절의 남은 범위를 확인한다.
3. 어절 내부 어간은 앞부분과 어간, 전체 어절을 정규화해 결합 경계를 검사한다.
4. 명사 병렬, 주석, 부정 연결, 명사 경계, 관형절 뒤 명령형을 차례로 검사하고 명사 머리를 관찰한다.

가르쳤다의 치다와 맞추는의 추다는 BareStemJunction에서 탈락했다.
버튼을 누른 채의 채다는 앞 논항까지 포함하는 0..20에서 위반이 확인된다.
누른 채만 입력하면 논항 근거가 부족해 미확정으로 남고 일치한다.
