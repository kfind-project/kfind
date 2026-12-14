# 같은 발생 위치의 token 대안

macOS 26.6.2 arm64, Node 26.15.0, Rust 1.97.0에서 e687894f9와 7f21d2f45의
`scripts/build-npm-package.sh` 산출물을 비교했다. 두 Core WASM의 SHA-256은
`31748b9c701371916726fe9aa2bc19d635ad1b03a818a3e874ab3f07aceb412b`다.
각 작업 트리에서 준비한 `n:영화` 매처로 `영화 를 봤다.`와 줄바꿈을 만 번 반복한 원문을
Raw, Fuzzy, 상세 결과로 검색했다. 문자열의 SHA-256은
`56d87327f87c6d61a580ea734f8bbbcc5da6ce2b498977b4902f9b3fb41d5702`다.

```sh
for i in 0 1 2 3 4 5; do
  for p in ../v23-batch .; do
    node docs/benchmarks/assets/occurrences.mjs "$p/packages/kfind/node.js"
  done
done
```

새 프로세스로 한 번 예열하고 다섯 번 측정했다. 검색 시간은 중앙값/최소/최대 기준으로
210.24/209.06/212.71ms와 209.73/208.47/210.44ms다. 중앙값 차이는 −0.24%이며
범위가 겹친다. 일치 20,000건의 JSON은 모두 11,012,701바이트로 SHA-256은
`e3dc9518ef13f9815b9861bff86578c5533af16369f66c84b33e0776166686d4`다.

발생 위치 10,000개의 인덱스 구성은 5.81/5.76/5.98ms가 추가로 들었다.
각 위치의 대표는 표준 일치이며 대안에서 조사 분리 복구를 모두 조회했다.
인덱스 JSON은 508,891바이트다. 측정 범위는 반복 입력에서의 변환 비용과 결과 보존이다.
