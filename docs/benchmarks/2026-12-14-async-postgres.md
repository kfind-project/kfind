# PostgreSQL 행의 비동기 소비

macOS arm64, Node 26.15.0, Rust 1.97, Core WASM
`78886d967b55c5e518c4c80e12cc6d356651599901a4faa9dd17ee6eb7572ff9`.
16cb9ff7a의 동기 visitor와 c4890419e 기반 비동기 어댑터를 같은 패키지에서 실행했다.
행을 받은 뒤부터 JSON과 SHA-256 누적까지 측정했다. [입력과 출력 해시](2026-12-14-postgres-results.md)는
두 경로에서 일치했다. 각 조합은 새 프로세스로 예열 1회와 측정 5회를 실행했다.

```sh
for i in 0 1 2 3 4 5; do
  for w in dense many; do
    for m in visitMatches visitMatchesAsync; do node tools/postgres/results.mjs "$m" "$w"; done
  done
done
```

| 입력과 API | 첫 일치 ms 중앙/최소/최대 | 전체 ms 중앙/최소/최대 | 최대 RSS KiB 중앙/최소/최대 |
| --- | --- | --- | --- |
| 한 문서 100,001건 동기 | 15.46/15.23/15.81 | 306.83/303.80/323.45 | 184336/182096/184704 |
| 한 문서 100,001건 비동기 | 19.72/18.72/23.22 | 675.65/628.29/912.15 | 203264/198240/205568 |
| 1,000문서 동기 | 13.50/12.04/14.65 | 30.73/27.05/39.14 | 124320/117584/129504 |
| 1,000문서 비동기 | 14.50/13.68/16.85 | 151.06/96.53/242.82 | 182400/156736/190864 |

빠른 소비자의 중앙 처리 시간은 각각 120%, 392% 증가했다. 짧은 필드도 매번
Worker에 보내므로 메모리에서 바로 처리할 때는 동기 visitor가 유리하다.
[느린 소비자 측정](2026-12-14-async.md)은 소비 대기 시간을 별도로 기록한다.
실제 DB 검증은 `node tools/postgres/test.mjs`와 `node tools/postgres/test-async.mjs`로
수행한다. HTTP 출력 중에는 한 연결에서 16행씩 읽고 출력이 밀리면 drain을 기다린다.

Docker 15.14, 로컬 Unix 소켓 16.16·17.6·18.7에서 115행과 112조건을
인덱스 없음·GIN·GiST로 검증했다. 같은 서버에서 HTTP와 풀, 소비 실패·취소 시
롤백과 Rust 100,001건 순서 검사를 통과했다. 16·18은 ICU와 pg_trgm을 포함해
소스에서 빌드했다. [18의 LIKE](https://www.postgresql.org/docs/18/functions-matching.html)는
비결정적 정렬 규칙을 지원한다. 이 조건에서 대소문자가 다른 A와 a가 일치하고
C에서는 구분됨을 확인했다. 15~17의 비결정적 LIKE는 SQLSTATE 0A000이다.
