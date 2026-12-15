# 관계 검색의 옵션 순서와 물리 행 처리

첫 인자만 검사하면 `--json --relation`이 거절된다. 일반 파서의 옵션 값과
`--` 경계를 보존하면서 관계 질의를 선택한다. 문서 검색의 첫 인자와 버전 검사는 유지한다.

| 항목 | 일반 | 관계 | 문서 |
|---|---|---|---|
| 파싱 | 공통 Args | 공통 Args, 반복 링크와 정책 | 첫 --documents 이후 원본 전달 |
| 경로 | stdin·ignore·glob·type | 같은 경로 해석과 순회 | 별도 실행 파일 |
| 입력 | 헤더 판별과 인코딩 선택 | NUL·문서 헤더 검사, UTF-8 BOM 제거, Raw 물리 행 | 추출 영역 |
| 출력 | 안전한 경로와 본문 | 같은 이스케이프, 행 기준 UTF-8, 미판정 근거 | 영역 좌표 |
| 실패 | 부분 결과와 코드 2 | 오류를 알리고 다음 입력 계속, 초과 행은 통째로 제외 | 하위 종료 상태 |

macOS 26.6.2 arm64, rustc 1.97.0에서 ebdaac7c0과 c06df0267을
`cargo build --locked --release -p kfind-cli --bin kfind`로 빌드한다.
기준 실행 파일은 target/p0-base로 복사한다. target/p0-data의 lexicon.bin SHA-256은
012a2ecfc9ee049cb48f655eb240fa2ed6fc739dfde01526078a976549246e88,
성분은 22da7fe51932b6173df3eb6392e100d81168fe60c20dda741ff58c99f681b3e1,
표준 입력은 cdcb5ca2b1f69e4a85b886922b63b7b08d92ba3a39bf2140b14456216706593c다.

```sh
scripts/benchmark-run.sh run --name relation-order -- zsh -c '
export KFIND_DATA_DIR=target/p0-data
for i in {0..5}; do
  bins=(target/p0-base target/release/kfind)
  (( i%2 )) && bins=(target/release/kfind target/p0-base)
  for b in $bins; do
    echo "$i $b"
    printf "평가가 마감되었다.\n" | /usr/bin/time -l "$b" --relation 0:1:subject --json "n:평가 v:마감되다" 2>&1 | grep -E "real|resident|relationConfirmed"
  done
done'
```

각각 첫 1회 예열 후 5회 교대 측정했다. 경과 시간은 양쪽 모두 중앙·최소·최대
0.04초로 표시됐다(0%, 0.01초 해상도). 최대 RSS의 중앙값(최소–최대)은
67,321,856(67,256,320–67,354,624)에서 67,452,928(67,321,856–67,534,848)
바이트로 0.19% 늘었다. 양쪽 모두 confirmed 0..25다.

```sh
export KFIND_DATA_DIR=target/p0-data
for b in target/p0-base target/release/kfind; do
  head -c 67108864 /dev/zero | tr '\0' x | /usr/bin/time -l "$b" --relation 0:1:subject --json 'n:평가 v:마감되다'
done
```

개행 없는 64 MiB 단일 행의 최대 RSS는 한 번씩 관찰했을 때 139,214,848과
67,993,600바이트였다. 검색 큐의 4 MiB 규모를 행 내용 한도로 택했다.
4,194,303·4,194,304·4,194,305·67,108,864바이트의 x 다음에 개행과 양성 행을
붙이면 후보의 최대 RSS는 각각 69,566,464·69,632,000·69,468,160·69,484,544바이트였다.
모두 2행을 찾았고 뒤 두 입력은 코드 2와 line_byte_limit을 반환했다.
큰 행 내부의 관계를 확인하려면 원문을 문장 단위로 나눠야 한다.

## 출력 소비자가 파이프를 닫은 경우

기준 3bca3fb5e와 후보 036125e37을 위 환경에서 `cargo build --locked --release -p kfind-cli --features robust,contextual-evidence`로 각각 빌드했다. [프로필 측정](2026-12-15-profiles.md)의 사전을 사용했다.

```sh
scripts/benchmark-run.sh run --name relation-pipe -- zsh -c '
export KFIND_DATA_DIR=target/p12-data
for i in {0..5};do
 bins=(target/p11-current-cli target/p01-pipe)
 ((i%2)) && bins=(target/p01-pipe target/p11-current-cli)
 for b in $bins;do
  echo "$i $b"
  printf "평가가 마감되었다.\n" | /usr/bin/time -l "$b" --relation 0:1:subject --json "n:평가 v:마감되다" 2>&1 | grep -E "real|resident|relationConfirmed"
 done
done'
```

1회 예열 뒤 교대 5회에서 양쪽 모두 confirmed 0..25이고 경과 시간은
중앙값 0.04초(0.04–0.05, 0%)다. RSS 바이트는 67,518,464(67,420,160–67,600,384)에서
67,371,008(67,272,704–67,420,160)로 0.22% 줄었다.
동일 입력의 출력 파이프를 먼저 닫으면 종료 상태가 2에서 0으로 바뀐다.
잘못된 UTF-8을 먼저 읽었을 때 후보는 코드 2를 반환한다.
