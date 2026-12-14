# 문서 추출과 검색

macOS 26.6.2 arm64, Rust 1.97.0, Node 26.15.0, LibreOfficeDev 26.8.0.0.alpha0에서
be84d4a17을 측정했다. `cargo build --locked --release -p kfind-cli --bin kfind -p kfind-documents --bin kfind-documents --example measure`로 빌드했다.

## 일반 입력

v23-base는 16b2c3ee3, kfind-v23은 68155ef15다. c1075ea28까지 Native의 파일 판정과
검색 구현은 68155ef15와 같다. [파일 판정 측정](2026-12-14-file-probe.md)과
같은 입력을 사용했다. 세 트리에서 release 기본 CLI를 사용하고 순서를 번갈아 바꿔
1회 예열 후 11회 측정했다. 파일 출력 순서를 정렬해 전체 결과와 종료 코드를 대조했다.

```sh
node -e 'const {spawnSync}=require("node:child_process");const times=[[],[],[]];let output;for(let i=0;i<12;i++)for(const j of i%2?[0,1,2]:[2,1,0]){const path=["../v23-base","../kfind-v23","."][j];const start=performance.now();const p=spawnSync(path+"/target/release/kfind",["--literal","--encoding","utf-8","SearchMatcher","../v23-base/specs"]);const elapsed=performance.now()-start;const sorted=p.stdout.toString().split("\n").sort().join("\n");output??=sorted;if(p.status!==0||output!==sorted)throw Error(p.stderr);if(i)times[j].push(elapsed)}console.log(times.map(row=>row.sort((a,b)=>a-b).map(n=>n.toFixed(2))))'
```

| Native | 중앙/최소/최대 ms | 실행 파일 바이트 |
| --- | --- | --- |
| v2.2.0 | 9.49/7.96/9.59 | 15351488 |
| 파일 판정 기준 | 9.59/8.04/11.27 | 15352176 |
| 후보 | 9.51/8.04/9.87 | 15353136 |

파일 판정 기준 대비 중앙값은 0.83% 감소했으며 측정 범위가 겹친다.
별도 실행 파일은 9,079,600바이트다. `cargo tree --locked -p kfind-cli`에서
pdfluent와 quick-xml, zip은 기본 CLI의 의존성에 포함되지 않는다.

## 문서별 비용

아래 HTML을 target/fixture.html로 저장하고 `soffice --headless --convert-to pdf --outdir target target/fixture.html`과
같은 명령의 `--convert-to 'docx:Office Open XML Text'`로 변환했다. 변환 시각과 폰트에 따라 파일이 달라진다.

```html
<!doctype html><html lang="ko"><meta charset="utf-8"><body>
<h1>보고서</h1><p>한글 <b>평</b>가 결과</p>
<table border="1"><tr><td>항목</td><td>점수</td></tr></table>
<p style="page-break-before:always">두 번째 문단</p></body></html>
```

PDF와 DOCX SHA-256은 각각 `1b674a1c20dfb60a9bda12b4f31e2329767aea4a6f33388e45ca54853e751a7f`,
`11dc1c8294ce29a0fcc67becf62a72817ae7d1b502a06bf619eed96ccfa271f3`이다.
[KIST 공개 예제](https://github.com/kist-aix/hwpx)의 HWPX는 Git blob으로 고정했다.
kfind-v23에 준비한 배포 성분 사전을 사용했다.

```sh
node -e 'const {execFileSync:e}=require("node:child_process");const input=e("gh",["api","repos/kist-aix/hwpx/git/blobs/fd2b4214624cdf990d268d379c7df79d8f5950ec","-H","Accept: application/vnd.github.raw+json"]);for(let i=0;i<6;i++) console.log(e("target/release/examples/measure",["../kfind-v23/target/component-resource/morphology-component-compact.kfc","n:평가","target/fixture.pdf","target/fixture.docx"]).toString().trim(),e("target/release/examples/measure",["../kfind-v23/target/component-resource/morphology-component-compact.kfc","n:역량","/dev/stdin"],{input}).toString().trim())'
```

첫 회 예열 후 5회의 중앙값과 최소·최대다. 파일 읽기와 엔진 초기화는 제외한다.
같은 프로세스에서 PDF 다음에 DOCX를 처리했다. HWPX는 별도 프로세스에서 측정했다.

| 형식 | 영역 수 | 추출 μs | 검색 μs | 관측 위치 |
| --- | --- | --- | --- | --- |
| PDF | 5 | 586/566/622 | 117/111/122 | 1쪽 7..13 |
| DOCX | 5 | 93/90/104 | 8/8/10 | 본문 문단 2의 7..13 |
| HWPX | 108 | 433/429/469 | 162/159/170 | 표 1과 3의 34..40, 7..13 |

세 파일은 경로 확인용이다. 전체 문서군의 추출 정확도나 읽기 순서를 추정하기에는 부족하다.

## Office 부품과 문단 위치

같은 환경과 위 세 입력에서 bef3c7532d0466af9d1a8fd1d844280f6148f887과
85d17c48f555c69e1f02b4cedc37bfd6c8658a5a를 비교했다. 후보는 XML 루트 요소를
확인하고 머리말·꼬리말·각주·미주를 구분한다. 위 measure 명령을 두 실행 파일에서
교대로 실행했다. 첫 회 예열 뒤 5회 중앙/최소/최대 μs다. WASM 빌드가 겹쳤다.

| 형식 | 추출 기준 | 추출 후보 | 검색 기준 | 검색 후보 |
| --- | --- | --- | --- | --- |
| PDF | 789/518/21416 | 613/540/5590 | 117/107/228 | 114/111/215 |
| DOCX | 100/95/195 | 94/92/199 | 10/10/19 | 9/8/18 |
| HWPX | 456/449/906 | 459/447/468 | 173/167/333 | 168/162/169 |

빌드가 끝난 뒤 같은 순서와 횟수로 관측한 값이다. 추출 중앙값은 PDF +2.87%,
DOCX −5.26%, HWPX −0.69%이며 세 형식 모두 측정 범위가 겹친다.

| 형식 | 추출 기준 | 추출 후보 | 검색 기준 | 검색 후보 |
| --- | --- | --- | --- | --- |
| PDF | 557/550/650 | 573/551/623 | 108/82/120 | 109/108/120 |
| DOCX | 95/90/97 | 90/86/94 | 8/7/10 | 7/7/8 |
| HWPX | 435/416/479 | 432/428/441 | 153/148/162 | 149/147/152 |

두 빌드의 영역 수와 적중 수는 PDF와 DOCX 각 5/1, HWPX 108/2다.
PDF와 DOCX의 `--extract`에서 양끝 공백을 제외한 보고서, 한글 평가 결과, 항목,
점수, 두 번째 문단의 순서와 텍스트를 대조했다. 두 판본 모두 각 5/5개가 일치했다.
PDF 페이지는 1·1·1·1·2, DOCX 문단은 1~5, 문단 3·4는 표 1의 첫 행 1·2열이다.

`kfind-documents --literal 질의 파일`에서 보고서, 평가, 항목, 점수, 문단을 각 해당
영역에서 기대하고 ‘보고서 한글’, ‘결과 항목’, ‘항목 점수’, ‘점수 두’, ‘없음’을 음성으로
두었다. 범위는 영역 순번과 원문에서 계산한 UTF-8 span, core, token 및 구조 위치로
확인했다. 아래는 TP/FP/TN/FN과 P/R/F1(%)이다. 계약 검토 0건으로 두 지표가 같다.
추출에 사용한 개발 표본이며 신규 독립 검수는 0건이다.

| 판본 | 형식 | 단위 | raw | raw P/R/F1 | 계약 | 계약 P/R/F1 |
| --- | --- | --- | --- | --- | --- | --- |
| 기준 | PDF | 문서·범위 각각 | 5/0/5/0 | 100/100/100 | 5/0/5/0 | 100/100/100 |
| 후보 | PDF | 문서·범위 각각 | 5/0/5/0 | 100/100/100 | 5/0/5/0 | 100/100/100 |
| 기준 | DOCX | 문서·범위 각각 | 5/0/5/0 | 100/100/100 | 5/0/5/0 | 100/100/100 |
| 후보 | DOCX | 문서·범위 각각 | 5/0/5/0 | 100/100/100 | 5/0/5/0 | 100/100/100 |

## JavaScript 영역 검색

4fd20b997의 문서 실행 파일은 9,087,312바이트다. 위 DOCX를 한 번 추출한 뒤
동일한 매처로 1,000회 검색했다. Node 26.15.0에서 한 회 예열 뒤 5회의 중앙값은
30.03ms(23.02~81.36ms)였다. 각 회 1,000건 모두 문단 2, UTF-16 범위 3..5였다.

```sh
node --input-type=module -e 'import {createKfind} from "./packages/kfind/node.js";import {execFileSync} from "node:child_process";const engine=await createKfind(); const matcher=await engine.compile("n:평가"); const doc=JSON.parse(execFileSync("target/release/kfind-documents",["--extract","target/fixture.docx"]));for(let i=0;i<6;i++){let count=0;const start=performance.now();for(let j=0;j<1000;j++){const r=engine.visitDocument(doc,matcher,({match,location})=>{if(match.start!==3||match.end!==5||location.paragraph!==2)throw Error("position");count++});if(!r.complete)throw Error("progress")}console.log(count,(performance.now()-start).toFixed(2))}matcher.free();engine.free()'
```
