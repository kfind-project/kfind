# 1 GiB 혼합 원문의 Literal 미적중 검색

`90f3e9eddd128d8988fc5d6e4c8312522baec91c`의 kfind 기본 Native release와
ripgrep 16.0.0을 비교했습니다. 두 도구는 1,073,741,824바이트에서 없는 고정
문자열을 찾으며 모든 실행에서 종료 코드 1을 반환했습니다. 이 측정에서 다루는
동작은 결과가 없는 디렉터리 전수 탐색입니다. [ripgrep 16.0.0](https://github.com/BurntSushi/ripgrep/releases/tag/16.0.0)

## 회차와 자원 사용

Apple M1 Max arm64, 32 GiB RAM, APFS, macOS 26.6.2, Rust 1.97.0을 사용했습니다.
두 명령을 한 번씩 실행해 파일 캐시를 예열하고, 새 프로세스 5회의 묶음을 5번 교대해
측정했습니다. 시간은 묶음 합계를 5로 나눴으며, RSS는 macOS `/usr/bin/time -lp`가
각 묶음에서 관측한 최대값입니다. 괄호는 회차의 최소·최대값입니다.

| 도구 | 스캔 시간 ms | 처리량 MiB/s | 최대 RSS MiB |
| --- | ---: | ---: | ---: |
| kfind Literal | 92.0 (76.0–96.0) | 11,130.43 (10,666.67–13,473.68) | 13.11 (13.00–13.23) |
| ripgrep `-F` | 38.0 (38.0–40.0) | 26,947.37 (25,600.00–26,947.37) | 5.41 (5.36–5.42) |

| 회차 | kfind 시간 ms | kfind 최대 RSS B | ripgrep 시간 ms | ripgrep 최대 RSS B |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 96.0 | 13,778,944 | 40.0 | 5,668,864 |
| 2 | 96.0 | 13,697,024 | 40.0 | 5,652,480 |
| 3 | 92.0 | 13,746,176 | 38.0 | 5,685,248 |
| 4 | 80.0 | 13,877,248 | 38.0 | 5,619,712 |
| 5 | 76.0 | 13,631,488 | 38.0 | 5,685,248 |

이 조건에서 kfind의 시간은 ripgrep의 2.42배였습니다. 스크립트의 기존 1.25배 시간 목표와
80% 처리량 목표의 판정은 실패였고, 16 MiB RSS 목표는 통과했습니다. 두 도구의
스레드 설정은 CLI 기본값입니다. 미적중 조건에는 첫 적중 지연이 없습니다.

## 입력과 실행 파일

seed `323301756484`로 1,024개 파일을 생성했습니다. 65,536바이트 파일 1,000개와
나머지 바이트를 나눠 담은 파일 24개입니다. 한글 줄 3,530,487개 중 NFC는 1,765,320개,
NFD는 1,765,167개이며 ASCII 줄은 14,114,455개입니다. 파일 이름 순으로 연결한
내용의 SHA-256은 `fbb57e78aec449eb75702a3bdc386d7aca49c7dedea6b870a249db2f4b61a2b7`입니다.

| 실행 파일 | 크기 B | SHA-256 |
| --- | ---: | --- |
| kfind | 14,624,544 | `ac6b5387e94a446569058acaaf210a1a3f5e09a108d4c5493965aab706d40c20` |
| `generate-corpus` | 595,536 | `8be59e9de0f672fd806d70c75171be563327d12884a1a694730711e0f2342eaa` |
| ripgrep | 3,833,536 | `de3a7aa933fb5f2ddfcbf6043b4276fe59d0df08bc91d9003e64050e834e4b24` |

`RG_BIN_DIR`에 ripgrep 16.0.0의 `rg`가 포함된 디렉터리를 지정합니다. 공식 스크립트는
`kfind --literal --quiet --no-ignore`와 `rg -F --quiet --no-ignore`에 같은 문자열
`kfind-희귀-검색-표식-7d4b` 및 디렉터리를 넘깁니다.

```sh
env -u RIPGREP_CONFIG_PATH PATH="$RG_BIN_DIR:$PATH" \
  KFIND_BENCH_REVISION=90f3e9eddd128d8988fc5d6e4c8312522baec91c \
  KFIND_BENCH_RUNS=5 KFIND_BENCH_SCAN_REPETITIONS=5 \
  KFIND_BENCH_REPORT="$PWD/target/ripgrep-1gib.md" scripts/benchmark-1gib.sh
```
