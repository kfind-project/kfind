# 비동기 Worker 재사용

macOS 26.6.2 arm64, Node 26.15.0, Rust 1.97.0, wasm-pack 0.15.0에서
`scripts/build-npm-package.sh`로 각 작업 트리를 준비했다. v23-base는 v2.2.0
16b2c3ee3, v23-worker-base는 c1075ea28, v23-batch와 pool은 a92c4d29e다.
세 빌드의 Core WASM SHA-256은
`31748b9c701371916726fe9aa2bc19d635ad1b03a818a3e874ab3f07aceb412b`다.
Literal 질의 100회에 매번 매처를 만들고 한 건의 전체 좌표를 확인한 뒤 해제했다.
same은 평가, different는 평가 뒤에 0부터 99까지의 번호를 붙였다.
스크립트 SHA-256은 `81ddd9d419d2efc3a8a29373dcb869b63012dcdf464e474f17fbab9453917f26`다.
각 조합은 새 프로세스에서 첫 회 예열 뒤 5회 측정한 지표별 중앙값이다.
총 시간에는 풀 종료 대기를 포함한다. 전용 Worker는 free 호출까지 측정한다.
요청 시간에는 큐 대기와 컴파일이 포함된다. 이벤트 루프는 1ms 해상도의 최대 지연이다.

## 동시 사용자 10명

```sh
for i in {1..6}; do for q in same different; do for d in v23-base v23-worker-base v23-batch; do echo -n "$d "; node scripts/benchmark-worker-pool.mjs ../$d/packages/kfind/node.js 0 10 $q || exit; done; echo -n 'pool '; node scripts/benchmark-worker-pool.mjs packages/kfind/node.js 1 10 $q || exit; done; done
```

| 트리와 입력 | 총 ms | p50 ms | p95 ms | p99 ms | 루프 ms | 최대 RSS KiB |
| --- | --- | --- | --- | --- | --- | --- |
| v23-base same | 674.41 | 58.28 | 132.87 | 148.33 | 32.69 | 442064 |
| v23-worker-base same | 524.62 | 40.09 | 114.69 | 151.56 | 29.47 | 419888 |
| v23-batch same | 554.41 | 45.11 | 128.33 | 156.07 | 20.64 | 430160 |
| pool same | 134.74 | 3.89 | 76.22 | 77.95 | 12.5 | 151104 |
| v23-base different | 476.98 | 41.12 | 112.78 | 118.64 | 24.87 | 423408 |
| v23-worker-base different | 476.18 | 39.28 | 99.1 | 102.73 | 20.09 | 438832 |
| v23-batch different | 468.33 | 37 | 100.04 | 103.59 | 16.6 | 449136 |
| pool different | 74.2 | 1.79 | 54.49 | 55.21 | 2.22 | 133536 |

기준 main의 전용 Worker 대비 1개 풀의 총 시간은 동일 질의에서 74.32%, 서로 다른 질의에서
84.42% 감소했다. 후보의 전용 경로는 각각 5.68% 증가, 1.65% 감소했다.
이 측정은 기동과 종료 비용에 민감하다. 사전 적재, 장문 처리와 DB 조회는 별도 부하다.

## 풀 크기와 동시성

별도 실행에서 0은 전용 Worker다. 각 Worker가 자체 WASM 인스턴스를 가진다.
RSS는 프로세스 전체를 측정하며 선형 메모리만의 크기는 알 수 없다.

```sh
for i in {1..6}; do for u in 10 50 100; do for w in 0 1 2 4 8; do if [[ $u != 10 && $w == 0 ]]; then continue; fi; for q in same different; do node scripts/benchmark-worker-pool.mjs packages/kfind/node.js $w $u $q || exit; done; done; done; done
```

| Worker 수, 사용자 수, 입력 | 총 ms | p50 ms | p95 ms | p99 ms | 루프 ms | 최대 RSS KiB |
| --- | --- | --- | --- | --- | --- | --- |
| 0 10 same | 364.37 | 30.02 | 81.89 | 84.28 | 13.46 | 454400 |
| 0 10 different | 333.39 | 28.03 | 74.4 | 80.59 | 13.17 | 460064 |
| 1 10 same | 65.31 | 1.42 | 50.07 | 50.61 | 2.14 | 127936 |
| 1 10 different | 65.12 | 1.39 | 49.61 | 50.23 | 1.42 | 129520 |
| 2 10 same | 69.45 | 1.01 | 56.45 | 56.98 | 2.12 | 169328 |
| 2 10 different | 65.15 | 0.92 | 53.69 | 54.16 | 2.15 | 168720 |
| 4 10 same | 68.96 | 0.66 | 59.02 | 59.6 | 3.46 | 245152 |
| 4 10 different | 69.16 | 0.66 | 60.11 | 60.68 | 2.52 | 240976 |
| 8 10 same | 81.58 | 0.52 | 72.89 | 74.27 | 5.85 | 365280 |
| 8 10 different | 81.51 | 0.65 | 72.49 | 73.36 | 8.04 | 369600 |
| 1 50 same | 64.53 | 7.77 | 55.5 | 55.86 | 1.35 | 127888 |
| 1 50 different | 65.04 | 7.55 | 55.02 | 55.39 | 2.1 | 127744 |
| 2 50 same | 66.26 | 5.76 | 59.56 | 59.85 | 1.88 | 170016 |
| 2 50 different | 65.39 | 5.81 | 58.03 | 58.43 | 1.93 | 170160 |
| 4 50 same | 69.75 | 3.68 | 62.86 | 63.07 | 2.35 | 245456 |
| 4 50 different | 70.94 | 3.84 | 64.06 | 64.25 | 1.91 | 247648 |
| 8 50 same | 84.82 | 4.52 | 73.55 | 73.65 | 5.06 | 370304 |
| 8 50 different | 82.6 | 6.37 | 73.68 | 74.07 | 5.42 | 372784 |
| 1 100 same | 67.47 | 57.79 | 64.26 | 64.73 | 1.33 | 130240 |
| 1 100 different | 66.16 | 57.01 | 63.04 | 63.54 | 2.11 | 129600 |
| 2 100 same | 65.91 | 59.15 | 62.51 | 62.79 | 2.15 | 171312 |
| 2 100 different | 65.3 | 58.58 | 61.74 | 62.08 | 2.08 | 170048 |
| 4 100 same | 70.08 | 63.53 | 66.33 | 66.54 | 3.22 | 243856 |
| 4 100 different | 69.9 | 63.04 | 65.95 | 66.28 | 4.72 | 247168 |
| 8 100 same | 88.24 | 73.1 | 80.99 | 81.87 | 5.48 | 345008 |
| 8 100 different | 86.44 | 74.87 | 77.38 | 77.48 | 7.29 | 356688 |

## Smart 사전과 Worker별 메모리

위 환경에서 1c02c5705a3db0e1568b43ec36de367af9e14d2c의 Core 패키지를
`npm pack --dry-run --json`으로 준비했다. 압축 크기는 15,028,546바이트,
shasum은 a069246692d78decfde740af6fdb761f6b4abf4e다. v2.2.0의
15,025,249바이트 대비 0.022% 늘었다. 같은 커밋의 별도 문서 실행 파일은
`cargo build --locked --release -p kfind-documents --example measure --bin kfind-documents`로
빌드했을 때 9,109,744바이트였다.

풀마다 Worker 수만큼 동시에 매처를 준비해 각 Worker에 사전을 로드했다.
첫 검색을 마친 직후 매처를 해제하고 다른 질의를 준비했다.
매처 해제 메시지가 처리되는 동안 다음 요청이 대기할 수 있어 대기 요청 수도
Worker 수로 지정했다. 첫 준비 시간에는 Worker 생성, 다음 준비 시간에는 해제 응답을
기다리는 시간이 포함된다. 검색 뒤 RSS는 프로세스 전체의 순간값이다.
WASM 선형 메모리와 런타임, 파일 캐시의 기여분은 분리할 수 없다.
종료 직후에도 RSS 일부가 남는다. 새 프로세스에서 한 번 예열하고 다섯 번 측정한
각 열의 중앙값이다.

| Worker | 시작 MiB | 첫 준비 ms | 첫 검색 뒤 MiB | 다음 준비 ms | 다음 검색 뒤 MiB | 종료 뒤 MiB |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 22.35 | 226.98 | 172.83 | 0.39 | 172.96 | 112.86 |
| 2 | 23.05 | 258.04 | 310.86 | 0.47 | 311.10 | 190.99 |
| 4 | 22.88 | 279.25 | 584.49 | 0.50 | 584.93 | 344.62 |
| 8 | 22.69 | 377.52 | 892.29 | 0.47 | 892.89 | 412.25 |

저장소 루트에서 실행한다. 출력 순서는 표와 같고 메모리 단위는 바이트다.

```sh
for workers in 1 2 4 8; do
  for i in {0..5}; do
    node -e '
    (async () => {
      const {createAsyncKfind} = await import("./packages/kfind/node.js");
      const workers = Number(process.argv[1]);
      const pool = await createAsyncKfind({workers, maxPendingRequests: workers, maxPendingBytes: 1024});
      const row = [workers, process.memoryUsage.rss()];
      try {
        for (const query of ["n:평가", "n:자료"]) {
          const start = performance.now();
          const matchers = await Promise.all(Array.from({length: workers}, () => pool.compile(query)));
          row.push(performance.now() - start);
          await Promise.all(matchers.map(async matcher => {
            const starts = [];
            await matcher.visitMatchesAsync("평가 자료", hit => { starts.push(hit.start) }, {scope:"raw"});
            if (JSON.stringify(starts) !== (query === "n:평가" ? "[0]" : "[3]")) throw Error(starts);
            matcher.free();
          }));
          row.push(process.memoryUsage.rss());
        }
      } finally {
        await pool.free();
      }
      console.log(...row, process.memoryUsage.rss());
    })()' "$workers"
  done
done
```
