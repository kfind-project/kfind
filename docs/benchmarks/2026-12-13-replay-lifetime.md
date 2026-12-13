# npm 임시 원문 수명

기준 `4ddcd3d3066c29d255e7ee6593bde80508fd79f9`, 후보 `7a311a9c0ec6c0e7616c5e434786a9e5577d2604`.
기준은 [제품 코드가 동일한 설치 파일](2026-12-13-search-stability.md#실행-계약-대조)을
별도 경로에 설치했다. macOS 26.6.2 arm64, Node 26.15.0에서 16 MiB ASCII 뒤에
한글이 나오는 stdin을 사용했다. SHA-256은
`80df0f6aa364f2b0365536f9a52cb6adf20045d6ad71d83e3ede38915e09ff10`이다.

새 프로세스로 예열 1회 후 순서를 바꿔 5회 측정했다. 첫 결과 한 건의 JSON 전체와
종료 상태가 같았다. 경과 ms 중앙값은 437→437(0%), 범위는 435–439→435–511,
최대 RSS 중앙값은 229490688→230342656 B였다. 이 플랫폼에서는 두 구현 모두 열자마자
파일 이름을 제거한다. Windows는 [마지막 핸들이 닫힐 때 삭제할 수 있다](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-deletefilew).

[종료 검사](assets/session-interrupt.mjs)는 ASCII 두 조각을 기록하고 다음 조각을
기다리는 동안 Worker와 자식 프로세스를 종료한다. 정상 반환, 소비자 예외와 디코딩
실패도 검사한다. [저장소 검사](../../scripts/test-npm-spool.mjs)는 권한을 제한한
디렉터리와 CI의 별도 64 KiB tmpfs에서 각각 EACCES와 ENOSPC 진단, 종료 코드 2,
다음 파일의 결과와 잔여 파일을 확인한다.

```sh
node docs/benchmarks/assets/session-interrupt.mjs
node scripts/test-npm-spool.mjs
scripts/benchmark-run.sh run --name replay-lifetime -- node -e 'const fs=require("fs"),assert=require("node:assert/strict"),crypto=require("crypto");const input=Buffer.from(("x".repeat(1023)+"\n").repeat(16384)+"걸었다.");console.log(crypto.createHash("sha256").update(input).digest("hex"));let a=["target/release-audit/previous/node_modules/@kfind/kfind/bin/kfind.js","packages/kfind/bin/kfind.js"];let ref;for(let i=0;i<=5;i++){for(let cli of a){let t=performance.now();let run=require("child_process").spawnSync("/usr/bin/time",["-l",process.execPath,cli,"--raw","--json","v:걷다","-"],{input,encoding:"utf8"});let ms=performance.now()-t;assert.equal(run.status,0,run.stderr);assert.equal(JSON.parse(run.stdout).line,16385);ref??=run.stdout;assert.equal(run.stdout,ref);console.log(i,cli.slice(0,6),Math.round(ms),run.stderr.match(/(\d+)\s+maximum resident set size/)[1])}a.reverse()}'
```
