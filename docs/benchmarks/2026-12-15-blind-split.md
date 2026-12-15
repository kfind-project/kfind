# 독립 질의 입력의 공개 예제 분리

30fc5114f와 353811c2d에서 공개 예제 한 행의 입력 검사를 1,000회 반복했다.
macOS 26.6.2 arm64, M1 Max, Python 3.13에서 예열 1회 뒤 교대로 5회 측정했다.
원문 이력 읽기와 네트워크는 제외했다.

기준 9.663 ms(9.564–9.692), 후보 10.698 ms(10.648–10.742)로 중앙값이
10.71% 늘었다. 검사당 약 1µs를 더 들여 공개 질의의 정규화 키와 작성자,
문서, 유사 문서 그룹, 질의 변형 그룹을 별도 파일로 가져온 최종 자료와 대조한다.
실제 검수 자료 1,000건의 처리량은 미측정이다.

```sh
scripts/benchmark-run.sh run --name public-split -- python3.13 -c '
import sys,subprocess,time,statistics
sys.path.insert(0,"tools/morph-compare/natural")
import independent as current
base={}
exec(subprocess.check_output(["git","show","30fc5114f:tools/morph-compare/natural/independent.py"]),base)
rows=[current.example()]
results=[[],[]]
for i in range(6):
 for j in ([0,1] if i%2==0 else [1,0]):
  check=[base["check"], current.check][j]
  t=time.perf_counter()
  for _ in range(1000): check(rows,[])
  if i:results[j].append((time.perf_counter()-t)*1000)
for values in results: print(min(values),statistics.median(values),max(values))'
```
