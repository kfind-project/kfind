# 코드와 주석이 섞인 입력의 검색 경계

## 경계와 반환 검증

[주석 구간 선별 측정](2026-12-13-structured-screening.md)에서 발견한 JS 입력은
코드 한 줄과 강조가 섞인 주석 한 줄, 빈 줄을 반복한다. Auto와 Comments는
연속된 단순 줄 주석의 독립 문장을 재시작 위치로 사용했다. 코드가 앞에 있는 이 입력은
첫 바이트부터 16,711,680바이트 이내에 재시작 위치를 찾지 못해 종료 코드 2를 냈다.

코드 형식별 렉서로 주석의 끝을 확인하고 그 줄의 나머지와 바로 다음 줄이 비었으면
두 줄바꿈을 포함한 지점에서 재시작한다. 주석 사이의 빈 줄은 연속 주석의 결합과
원문의 줄 넘김 문맥을 모두 끊는다. 문자열 내부의 구분자, 열린 중첩 주석과 아직
이어질 수 있는 줄 주석에는 이 경계를 적용하지 않는다.

회귀 테스트에서 디코더 작업 공간을 65,536바이트로 지정해 같은 입력 오류를 재현했다.
JS, Rust, Python, SQL, Lisp, HTML과 일반 텍스트에서 Auto와 Comments의 일치와
물리 좌표, 앞뒤 문맥, 검증 상태를 확인했다. 별도로 7개 형식에서 따옴표와 열린
주석 등으로 독립성을 확인할 수 없는 사례를 대조했다.

CLI에서는 `InputScope::for_extension`과 `InputFormat::for_extension`의 코드
확장자 24개와 일반 텍스트 대조군 1개에 두 범위를 적용했다.

| 주석 형식   | 확장자                                                             | 기준 입력 오류 | 후보 입력 오류 |
| ----------- | ------------------------------------------------------------------ | -------------: | -------------: |
| C 계열      | js, jsx, ts, tsx, mjs, cjs, mts, cts, c, h, cc, cpp, cxx, hpp, hxx |          30/30 |           0/30 |
| Rust        | rs                                                                 |            2/2 |            0/2 |
| 해시        | py, pyi                                                            |            4/4 |            0/4 |
| SQL         | sql                                                                |            2/2 |            0/2 |
| 세미콜론    | el, lisp, scm                                                      |            6/6 |            0/6 |
| HTML        | html, htm                                                          |            4/4 |            0/4 |
| 일반 텍스트 | txt                                                                |            1/2 |            0/2 |

각 입력은 `x` 8,192개로 구성한 줄, 형식별 주석으로 감싼 `내용` 한 줄과
공백 한 칸과 탭 하나가 있는 줄을 1,024회 반복한 뒤 `사용자` 주석과 빈 줄을
추가한 단위를 두 번 연결했다. 줄바꿈은 CRLF, 일반 텍스트의 주석 표시는 `//`였다.
각 형식에서 시작 표지와 본문 사이에 공백 한 칸, HTML에서 닫는 표지 앞에 공백
한 칸을 넣었다. `--embedded --json --no-ignore --no-pager --threads 1 n:사용자`에
Comments만 `--comments`를 추가했다. 후보 50건은 각각 두 줄의 절대 위치와
두 core의 시작·끝을 보존했다. 기준에서 성공한 일반 텍스트 Auto는 JSON 전체가 같았다.

## Native 비용

기준은 `ddbf3c50913e59f4748339dbfec230f474fab870`이다. 후보는 이 기준에
`crates/kfind-matcher/src/structured/{comments,scope}.rs`와
`crates/kfind-search/src/input.rs`를 반영한 트리
`c39d1006bc97f89bdd17820b5271f5727d5f7115`다.
[환경과 리소스](2026-12-13-structured-screening.md#실행-조건)는 같고
실행 파일 SHA-256은 각각 `5a2b20baa3cebcdaa667491cf595cd239afd5306338de74c660697ea67210790`,
`c44ffc8d1b36353141bdd6b4b45f19ae7f691ccb0629dadfc26edd8d719b0c09`이다.
단일 스레드 count를 새 프로세스에서 예열 1회 후 5회 측정했다.
[표본과 전체 JSON 해시](assets/2026-12-13-structured-comments.jsonl)

| JS 1 MiB `걷다` |  시간 중앙값 ms | 시간 변화 | 최대 RSS 중앙값 MiB |
| --------------- | --------------: | --------: | ------------------: |
| Raw             |   55.36 → 55.13 |    −0.42% |       63.39 → 63.47 |
| Auto            | 251.08 → 252.66 |    +0.63% |       65.36 → 64.58 |
| Text            | 229.22 → 228.44 |    −0.34% |       66.00 → 66.48 |

1 MiB에서 세 모드의 기준·후보 상세 반환 해시와 종료 상태가 일치했다.
Auto·Text는 23,301줄, Raw는 0줄을 반환했다. 검색 경계가 달라진 Auto는
최초 JSON이 별도 1회 관측에서 53.5 → 52.2 ms였다.

JS 100 MiB와 1 GiB에서 `n:빗자루`의 Auto는 기준이 입력 오류로 끝났다.
후보는 두 입력에서 진단 없이 0줄을 반환하고 종료 코드 1로 끝났다.
100 MiB 후보의 Raw·Auto·Text 중앙값은 각각 86.10, 3,221.14, 667.51 ms였다.
1 GiB Auto는 전체 처리 여부를 확인한 1회 관측에서 33.18초와 최대 RSS
65,929,216바이트를 기록했다. 1 GiB 입력의 SHA-256은
`9958c608666391b97a6b7ef5f2685672ee1bc0ba11206cf36dedcf16c36b4a9a`다.

```sh
cargo build --release --locked -p kfind-cli --bin kfind --features contextual-evidence
for mib in 1 100 1024; do
  node docs/benchmarks/assets/make-structured-workload.mjs comments "$((mib*1048576))" "comments-$mib.js"
done
scripts/benchmark-run.sh run --name structured-code-boundary -- node docs/benchmarks/assets/structured-throughput.mjs "$BASE" "$CAND" "$DATA" comments-1.js
KFIND_BENCH_QUERY=n:빗자루 scripts/benchmark-run.sh run --name structured-code-boundary -- node docs/benchmarks/assets/structured-throughput.mjs "$CAND" "$CAND" "$DATA" comments-100.js
scripts/benchmark-run.sh run --name structured-code-1g -- /usr/bin/time -lp "$CAND" --data-dir "$DATA" --no-pager --no-ignore --threads 1 --count n:빗자루 comments-1024.js
```
