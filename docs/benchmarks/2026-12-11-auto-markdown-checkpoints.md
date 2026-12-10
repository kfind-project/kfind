# Auto의 Markdown 경계 검사 비용

Apple M1 Max arm64, macOS 26.6.2, Rust·Cargo 1.97.0에서 f1bb6bb1179b31304189e961659cf107392da54a와 4384b9e3133e038c64e4d73ecc93741771bc265b의 release 실행 파일을 비교했다. 두 실행 파일은 `cargo build --locked --release -p kfind-cli --bin kfind`로 빌드했다.

100 MiB 연속 Wikimedia 입력의 SHA-256은 d8cd398ad5577b66e453f7599f722659c9c556abe21ad58e11ffa892952ab048이다. 전체 품사 자료는 83dbefd455b04d9e8a00e059f34711ec6e31cfb9dcf4f48a72f27c12654a94d0, 성분 자료는 fb094e7244de83f88f76c1fa9e58491866048bb9d91c1ec6e1663c5c1e5bf1e4다. KFIND_DATA_DIR로 두 실행 파일에 같은 자료를 제공했다.

## 프로파일과 변경

기준선의 Auto count 실행을 sample PID 2 1로 관측했다. 1 ms 간격 표본의 스택 상단에서 Markdown parser_cost가 199개, 앵커 적중기가 190개, 주석 렉서 Comments::next가 178개였다. 이 표본은 실행 내 비용 위치를 확인하기 위한 것으로 아래 wall time과 별도로 취급한다.

형식 힌트가 없는 Markdown의 주석 렉서는 상태 전이가 발생할 ASCII 구분자까지 한 번의 바이트 순회로 이동한다. 렉서와 따옴표·코드 펜스·주석 판정은 그대로 사용한다. Markdown 경계의 작업 공간 검사는 본문, 경계 확인용 정의, 임시 복사본의 비용을 한 검사로 합산한다.

## 실행 시간 및 RSS

```sh
/usr/bin/time -lp kfind --threads 1 --count --no-pager --no-ignore 걷다 INPUT
```

Raw와 Text는 각각 --raw, --text를 명령에 추가했다. 실행 파일과 입력 범위의 순서를 회전하고 각 조합의 예열 1회 후 5회를 기록했다. 시간은 프로세스 생성부터 종료까지의 단조 시계, RSS는 macOS time의 최대값이다. 표는 중앙값 [최소, 최대]다.

| 범위 | 기준선 ms | 후보 ms | 시간 변화 | 기준선 RSS MiB | 후보 RSS MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Raw | 340.08 [338.69, 341.30] | 343.96 [339.69, 357.26] | +1.14% | 64.47 [64.45, 64.64] | 64.66 [64.55, 64.78] |
| Auto | 3680.86 [3679.88, 3699.33] | 3126.22 [3124.27, 3245.06] | −15.07% | 88.06 [88.02, 88.64] | 88.06 [87.55, 88.28] |
| Text | 2653.04 [2640.56, 2678.43] | 2484.93 [2467.28, 2486.75] | −6.34% | 87.91 [87.73, 88.02] | 88.23 [87.30, 88.64] |

각 범위의 전체 JSON Lines가 기준선과 후보에서 바이트 단위로 일치했다. Raw와 Auto는 577줄·고유 core 645개, Text는 570줄·고유 core 635개를 반환했다. Raw와 Auto의 출력 SHA-256은 ffc2c7a7c5c1418db4e5999210243e74ead626fb3ed9c63aecf4e994bb2bb46d다. Text는 4e7d9ad65fc8301d3d52ded6cec8d8e5e1d83e6e27ce9b12664a5ec9f5058863이다.

1 GiB 연속 원문은 Raw가 5,991줄을 반환하고 Auto 전체 열거는 참조 의존성으로 오프셋 0에서 종료 코드 2를 반환한다.
