# kfind

로컬 wheel을 `python -m pip install --no-index --find-links dist kfind`로 설치합니다.
`python -m kfind --version`으로 이 환경의 CLI를 확인합니다. 배포 자료와 고지는
패키지의 `share/kfind`에 있습니다.

## 반복 검색

```python
import json
import kfind

with kfind.Engine() as engine:
    with engine.compile("v:걷다") as matcher:
        for text in ["길을 걸었다.", "비가 왔다."]:
            result = matcher.search(text)
            print(json.dumps(result.to_dict(), ensure_ascii=False))
```

`matcher.count(text)`와 `matcher.is_match(text)`는 일치 목록을 만들지 않고
`Summary`를 반환합니다. `count`는 방문한 수이고 `matched`는 적중 여부입니다.
`is_match`는 첫 적중에서 멈추므로 적중 시 `enumeration`은 `limited`입니다.
전체 개수는 `enumeration`과 `verification`이 모두 `complete`일 때 확정합니다.
검증 미완료는 `verification`에 표시하며 실행 오류는 예외로 전달합니다.
검색 프로필과 표시 제한은 `precision_profile`, `presentation_limited`로 읽습니다.
`if result`, `not result`와 `bool(result)`로 집계 결과를 판정하면
`TypeError`가 발생합니다. 한 건이라도 찾으면 적중을 확인할 수 있습니다.
미적중은 열거와 검증이 모두 끝났을 때 확정합니다.

```python
import kfind

with kfind.Engine() as engine, engine.compile("v:걷다") as matcher:
    for text in ["길을 걸었다.", "비가 왔다."]:
        result = matcher.is_match(text)
        if result.matched:
            print("적중")
        elif result.enumeration == result.verification == "complete":
            print("미적중")
        else:
            print("미확정", result.enumeration, result.verification)

        total = matcher.count(text, limit=10)
        if total.enumeration == total.verification == "complete":
            print("전체 개수", total.count)
        else:
            print("확인한 개수", total.count)
```

단건은 `kfind.search("v:걷다", text)`로 검색합니다. 일치의 start와 end는 Python 문자열,
start_byte와 end_byte는 UTF-8 원문의 반개구간입니다. text는 외곽 문자열이고 fragments가
있으면 각 start와 end 바이트 쌍이 실제 조각입니다. details=True이면 분석 근거와 대안을 포함합니다.
[옵션과 자료 프로필](../../crates/kfind-capi/README.md)은 C와 같습니다. data_dir에는 pathlib.Path를 넘깁니다.

`details=True`로 검색한 일치의 `details["primary"]["atoms"][0]["origins"]`에서
질의 원형과 품사, 출처를 읽습니다. `details["alternatives"]`의 각 분석도 같은 구조입니다.

```python
import kfind

hit = kfind.search("v:걷다", "걸으셨다", morphology=True).matches[0]
origin = hit.details["primary"]["atoms"][0]["origins"][0]
assert origin["morphology"]["prefinals"] == ["-시-", "-었-"]
points = origin["morphology"]["coordinates"]["prefinals"]
assert points[0] == points[1] and points[0]["status"] == "shared"
span = points[0]["range"]
raw = "걸으셨다".encode()
start, end = (len(raw[:span[key]].decode()) for key in ("start", "end"))
assert "걸으셨다"[start:end] == "셨"
```

`morphology=True`는 상세 결과를 포함합니다. 외곽 범위는 문자 인덱스이고 상세 근거의
범위는 UTF-8 바이트입니다. `coverage`에서 해당 항목이 `complete`일 때만 빈 목록이 부재를 뜻합니다.

빈 matches는 반환된 일치가 없다는 뜻입니다. progress.enumeration이 limited이면 한도에
도달했습니다. diagnostics.verification이 complete인지, presentation_limited가 false인지
확인하세요. KfindError.code는 인자 1, UTF-8 2, 질의 3, 자료 4, 정책 5, 내부 오류 6입니다.
[문자열 예제](examples/search.py)와 [파일 예제](examples/files.py)를 참고하세요.
파일 검색은 `python -m kfind --json v:걷다 ./texts`의 JSON Lines를 순서대로 처리하고
종료 코드 0(일치), 1(미일치), 2(오류·부분 결과)를 확인합니다.

## 소스 빌드

저장소 루트에서 Python 3.11 이상과 저장소의 Rust 도구 체인으로 실행합니다.

```sh
scripts/build-full-pos.sh target/full-pos
scripts/build-component-resource.sh target/component
scripts/build-predicate-frames.sh --frozen target/frames
python tools/release/build_native.py
python -m pip install build
python -m build --wheel -o dist packages/python
python tools/release/sdk.py dist
python tools/release/check_native.py
```

빌드 디렉터리에는 해당 플랫폼의 wheel 한 개만 둡니다. 배포용은 Native SDK 워크플로에서
플랫폼 의존성을 검사한 뒤 SDK를 생성합니다. 검증 대상은 CPython 3.10–3.15,
glibc Linux x86_64·aarch64, macOS arm64·x86_64, Windows x64입니다.
설치할 환경의 플랫폼 태그와 해당 빌드의 native-manifest.json을 대조하세요.
