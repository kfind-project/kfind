# Python과 C SDK 호출 비용

Apple M1 Max, macOS 26.6.2, Rust 1.97.0, CPython 3.15.3에서
d2dd35657636b9b3cfd32f46b0af38c16bb57644와 a97360efffa317a3eeb8f7a4e7fef78bfed32c41을
비교했다. 일반 release 빌드와 동일한 standard 자료를 사용했다.
[빌드 절차](../../packages/python/README.md)로 생성한 SDK와 wheel을 사용한다.

```sh
cargo build --release --locked -p kfind-capi --example reference
cc -std=c11 -Itarget/sdk/include target/sdk/examples/search.c -Ltarget/sdk/lib -lkfind_abi1 -Wl,-rpath,"$PWD/target/sdk/lib" -o target/c11
python packages/python/tests/benchmark.py
```

질의는 `v:걷다`, 원문은 `길을 걸었다.`이다. SHA-256은
`a5349de8f28ebe03ce281dd32cf0208307807a714047d4228a4a777b4296a6e1`이다.
1 MiB 입력은 각 행을 공백으로 256바이트까지 채워 4,096회 반복했다.
SHA-256은 `61b3406f4be6d47e2114b9bdb2ab266fd32c7cd943252ef9b097b01f795c63e9`이다.
프로세스별 예열 1회 후 5회 측정했다. 시간은 ms, 최대 RSS는 MiB이며 분산은 모집단 기준이다.

| 측정 | 중앙값 | 최소 | 최대 | 분산 |
| --- | ---: | ---: | ---: | ---: |
| Rust 직접 1만 회 | 146.047 | 144.643 | 149.046 | 2.277 |
| Rust RSS | 62.125 | 62.031 | 62.203 | 0.004 |
| C 1만 회 | 156.144 | 154.728 | 157.085 | 0.641 |
| C RSS | 62.313 | 62.266 | 62.453 | 0.005 |
| CLI 단발 | 53.274 | 52.792 | 53.841 | 0.175 |
| CLI RSS | 63.547 | 63.406 | 63.578 | 0.004 |
| Python import | 8.640 | 8.015 | 9.860 | 0.410 |
| 엔진 | 3.174 | 3.130 | 3.271 | 0.002 |
| 자료 적재와 컴파일 | 62.466 | 61.674 | 64.101 | 0.666 |
| 첫 검색 | 0.249 | 0.242 | 0.338 | 0.001 |
| Python 매처 1만 회 | 203.630 | 199.124 | 205.592 | 6.157 |
| Python 전체 RSS | 147.453 | 146.359 | 150.031 | 1.637 |
| 1 MiB 검색과 JSON 생성 | 43.670 | 42.768 | 45.044 | 0.601 |
| JSON 복사와 해석 | 2.200 | 2.096 | 2.270 | 0.004 |
| 좌표와 객체 생성 | 118.141 | 116.709 | 119.798 | 1.304 |
| 상세 검색과 JSON 생성 | 90.840 | 90.391 | 91.743 | 0.230 |
| 상세 JSON 복사와 해석 | 23.010 | 22.511 | 24.457 | 0.499 |
| 상세 좌표와 객체 생성 | 120.528 | 119.505 | 121.589 | 0.448 |

Rust와 C는 시작·자료 적재를 포함한다. Python 반복은 매처를 준비한 뒤 측정했다.
Python RSS에는 두 대량 검색도 포함한다. 설치 디렉터리는 64,684 KiB였다.
기존 CLI 비교는 두 트리에서 `cargo build --release --locked -p kfind-cli --bin kfind` 후
같은 원문을 표준 입력으로 `kfind --data-dir target/sdk/share/kfind v:걷다`에 전달하고
Python subprocess.run의 경과 시간을 측정했다. 기준 48.192 ms(47.815–48.568, 분산 0.062),
후보 48.596 ms(47.998–49.004, 분산 0.121)로 중앙값은 0.84% 증가했다.
출력은 같았고 범위가 겹쳐 지속적 회귀 여부를 판단하기 어렵다.
