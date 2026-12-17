# C ABI v1

해당 플랫폼 SDK를 풀고 루트에서 실행합니다. Linux에서는 아래 명령을 사용합니다.
macOS에서는 실행 시 DYLD_LIBRARY_PATH를 지정하거나 링크할 때 아래처럼 rpath를 지정합니다.

```sh
cc -std=c11 -Iinclude examples/search.c -Llib -lkfind_abi1 -Wl,-rpath,"$PWD/lib" -o search
./search "{\"resource_profile\":\"standard\",\"data_dir\":\"$PWD/share/kfind\"}"
```

Windows x64 개발자 명령 프롬프트에서는
`cl /utf-8 /std:c11 /Iinclude examples\search.c /Fe:bin\search.exe /link lib\kfind_abi1.lib`로 빌드합니다.
실행 파일과 DLL을 같은 디렉터리에 두고 data_dir에는 슬래시로 구분한 절대 경로를 넣습니다.
Go 예제는 cgo와 같은 라이브러리 탐색 경로를 사용합니다.

버전은 kfind_version으로 확인합니다. 빈 설정은 standard이며 외부 자료가 필요한 질의에
data_dir가 필요합니다. minimal은 내장 자료를 사용하며 full은 precise에서 프레임도 읽습니다.
컴파일 옵션은 mode(smart 기본, exact, broad, literal), derived, max_gap, fuzzy, precise입니다.
검색 옵션은 scope(auto 기본, raw, text, comments), extension(기본 빈 문자열), limit, details, morphology입니다.
불리언 기본값은 false이고 숫자는 생략할 수 있습니다. literal과 형태 옵션, broad와 fuzzy는 함께 쓸 수 없습니다.

`kfind_count`는 호출자 소유의 `kfind_summary`에 count, matched, enumeration,
verification, precision_profile, presentation_limited를 씁니다. limit에 NULL을
넘기면 전체를 세고 1을 가리키는 포인터를 넘기면 첫 적중에서 멈춥니다.
KFIND_OK일 때만 구조체를 읽습니다. 상태 문자열은 정적이고 프로필이 없으면
precision_profile은 NULL입니다. 전체 개수를 확정하려면 enumeration과
verification이 모두 complete인지 확인합니다. 집계에는 해제할 버퍼가 없습니다.
[C 집계 예제](examples/count.c)는 첫 적중, UTF-8 오류, 매처 재사용을 보여 줍니다.

`kfind_search` 결과는 원문별 JSON 객체입니다. start_byte와 end_byte는 UTF-8 반개구간이고 fragments의
start와 end는 분리된 실제 원문 조각입니다. 빈 배열이면 연속 구간입니다. 일치가 없어도
progress.enumeration과 diagnostics.verification이 complete인지, presentation_limited가
false인지 확인합니다. 메모리는 include/kfind.h의 수명 계약을 따릅니다. 패닉 복구는
unwind에 한정되며 프로세스 중단과 메모리 고갈은 복구할 수 없습니다.

details를 켜면 primary와 alternatives의 각 atom은 origins 배열을 제공합니다.
각 항목의 lemma, pos, fine_pos, source는 analysis_index가 가리키는 질의 분석입니다.
예를 들어 v:걷다로 걸었다를 찾으면 걷다, verb, verb, forced를 얻습니다.
literal의 lemma는 null입니다. 결과를 읽을 때 추가 필드를 허용하세요.

활용 근거를 요청하면 상세 결과도 포함합니다. 예제의 검색 호출을 다음처럼 작성하면
걸었다의 `details.primary.atoms[0].origins[0].morphology.prefinals`에 `-었-`이 담깁니다.

```c
const char options[] = "{\"morphology\":true}";
check(kfind_search(matcher, (const uint8_t *)text, strlen(text),
                   (const uint8_t *)options, sizeof(options) - 1, &result, &error), &error);
```
