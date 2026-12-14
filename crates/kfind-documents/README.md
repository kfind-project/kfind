# 문서 검색

`kfind-documents`는 PDF와 DOCX, HWPX를 독립된 텍스트 영역으로 추출해 검색합니다.
기본 CLI와 별도로 설치합니다.

## 선택 설치

[GitHub Release](https://github.com/kfind-project/kfind/releases)에서 사용하는 버전과
플랫폼에 맞는 `kfind-documents-<대상>-<버전>.tar.gz`와 `.tar.gz.sha256`을 받습니다.
macOS는 `aarch64-apple-darwin` 또는 `x86_64-apple-darwin`, Linux는
`x86_64-unknown-linux-gnu` 또는 `aarch64-unknown-linux-gnu`, Windows는
`x86_64-pc-windows-msvc`를 선택합니다.

아래 명령은 압축본과 검증 파일 한 쌍만 있는 디렉터리에서 실행합니다.

```sh
shasum -a 256 -c kfind-documents-*.tar.gz.sha256
mkdir -p "$HOME/.local/kfind-documents/$VERSION"
tar -xzf kfind-documents-*.tar.gz -C "$HOME/.local/kfind-documents/$VERSION"
export PATH="$HOME/.local/kfind-documents/$VERSION/bin:$PATH"
kfind-documents --version
```

`VERSION`에 설치할 버전을 설정하고 검증 결과가 OK일 때만 압축을 풉니다.
Windows에서는 PowerShell의 `Get-FileHash -Algorithm SHA256`으로 값을 대조하고
`tar -xzf`로 푼 디렉터리의 `bin`을 PATH에 추가합니다. 버전별로 경로를 분리하고
제거할 때 해당 PATH 항목과 설치 디렉터리를 삭제합니다. 형태 검색에는 같은 릴리스의
`kfind-component-<버전>.tar.gz` 안에 있는 성분 사전을 사용합니다.
Homebrew와 Chocolatey로 기본 CLI를 설치한 경우에도 문서 실행 파일은 별도로 받습니다.

## 소스 빌드와 검색

```sh
cargo build --locked --release -p kfind-documents
target/release/kfind-documents --literal --type pdf --type hwpx 평가 ./reports
target/release/kfind-documents --component target/component-resource/morphology-component-compact.kfc --fuzzy n:평가 report.docx
```

## 파일 탐색과 검색 옵션

`kfind --documents`는 같은 버전의 문서 CLI를 실행 파일 옆에서 찾고 이어서 PATH에서 찾습니다.
첫 인자로 지정합니다. 기본 출력은 경로와 페이지 또는 XML 부품·문단, 영역 텍스트입니다.
`--json`으로 JSONL을 선택합니다. 직접 실행하는 `kfind-documents`는 JSONL이 기본이고
`--plain`으로 텍스트를 선택합니다.

```sh
kfind --documents --precise 'n:평가 v:마감되다' ./reports
kfind --documents --count --glob '*.hwpx' --sort path 평가 .
kfind --documents --json --fuzzy-recall --limit 5 평가 ./reports
```

기본 Smart 외에 `--exact`, `--broad`, `--literal`을 선택할 수 있습니다.
형태 검색은 `--derived`, `--max-gap`, `--fuzzy`, `--fuzzy-recall`, `--precise`를 지원합니다.
`--data-dir`, `KFIND_DATA_DIR` 순으로 사전 디렉터리를 지정할 수 있습니다. 자동 탐색은
실행 파일 기준 `../share/kfind`, XDG 사용자 데이터 경로, 저장소 생성 경로와 Homebrew 경로를
확인합니다. `--component`는 성분 파일을 직접 지정합니다. 설치한 Full POS와 보강 용언,
Precise 문형 자료도 함께 사용합니다.

재귀 탐색은 기본 CLI의 ignore 규칙을 따릅니다. `--hidden`으로 숨김 파일을 포함하고
`--no-ignore`로 ignore 규칙을 해제하며 `--follow`로 링크를 따라갑니다.
PDF 버전 헤더와 ZIP 시그니처로 후보를 골라 내부 구조를 검사합니다.
디렉터리에서 일반 텍스트와 지원 범위 밖의 형식은 건너뜁니다. 같은 파일을 직접 지정하면
`Unsupported`로 보고합니다. 일반 텍스트와 표준 입력에는 `kfind`를 사용합니다.

단일 문서의 텍스트와 위치는 `kfind-documents --extract report.pdf`로 JSON을 출력합니다.
JavaScript에서 파싱한 값을 `engine.visitDocument(document, matcher, emit)`에 전달하면
영역 단위로 검색할 수 있습니다. 반환 좌표는 영역 텍스트의 UTF-16 코드 단위입니다.

## 위치와 완료 상태

JSONL의 `match` 레코드에서 `document`는 경로, `region`은 0부터 시작하는 영역 순번입니다.
`match.span`, atom의 core와 token, 조각 및 복구 편집은 해당 영역의 논리 문자열에 대한
UTF-8 바이트 반열린 범위입니다. `matchedText`에는 일치 부분만 담습니다.
같은 범위의 분석 대안은 `alternatives`에 있습니다.

- PDF는 1부터 세는 페이지와 텍스트 영역 경계 [왼쪽, 아래, 오른쪽, 위]를 제공합니다.
  페이지의 텍스트가 같은 확대·축소와 이동을 사용하면 세로축 반전을 포함해 좌표를 변환합니다.
  회전이나 복수 변환, Form XObject가 있는 페이지에서는 블록 좌표와 화면 위치가 다를 수 있습니다.
  페이지별로 위에서 아래, 같은 높이에서 왼쪽부터 읽습니다. 기준선과 높이가 같고
  간격이 글자 높이의 절반 미만인 조각을 연결합니다. 줄을 넘는 단어와 다단 문서의
  읽기 순서, 촘촘한 표의 셀 경계에는 오류가 생길 수 있습니다.
- DOCX는 본문 뒤에 관계 파일에 연결된 머리말·꼬리말·각주·미주를 처리합니다.
  하이퍼링크의 표시 텍스트와 삽입된 텍스트를 포함하고 같은 문단의 run을 연결합니다.
  삭제·이동 전 내용, 직접 숨긴 run, 주석 본문, 그림 대체 텍스트와 개체는 제외합니다.
  상속 스타일의 숨김 속성과 인쇄 페이지 배치는 해석하지 않습니다.
- HWPX는 manifest의 섹션을 spine 순서로 읽습니다. 중첩 문단과 표를 만나는 지점에서
  영역을 나눕니다. XML 위치는 부품 경로와 1부터 세는 문단 및 표·행·셀의 등장 순번입니다.
  병합 셀의 화면 좌표는 렌더링에 따라 달라집니다.

XML 위치의 `story`는 본문(`body`), 머리말(`header`), 꼬리말(`footer`),
각주(`footnote`), 미주(`endnote`)를 구분합니다. 부품의 루트 요소가
관계나 manifest의 종류와 다르면 `Invalid`를 반환합니다.

`--count`와 `end.count`는 문서 안에서 반환한 물리적 일치 수입니다. 같은 일치에 딸린
대안은 한 번만 셉니다. `--limit`에 도달하면 해당 문서의 열거를 멈추고
`enumeration=limited`를 기록합니다. `--quiet`은 전체 검색의 첫 일치에서 종료합니다.
`end.complete`는 추출과 검증, 열거의 완료 여부입니다. PDF에서 읽은 텍스트가 없는 페이지는
`pagesWithoutText`에 남기고 미완료로 보고합니다. OCR은 수행하지 않습니다.
암호화 감지, 손상, 한도 초과는 각각 `Encrypted`, `Invalid`, `Limit`로 전달합니다.
추출·검증 미완료나 오류가 있으면 종료 코드 2, 그 외에는 일치 시 0, 미일치 시 1입니다.
`--limit`으로 열거만 제한하면 `complete: false`여도 일치 시 0입니다.

## 자원과 신뢰 경계

CLI는 파일 64 MiB, 페이지 1만, 영역 10만, 객체 100만을 허용합니다.
객체 수는 PDF 객체와 추출 블록 또는 ZIP 항목과 읽은 XML 시작 요소의 합입니다.
128 MiB 예산을 XML 부품의 압축 해제 합계와 추출한 텍스트·XML 위치 합계에 각각 적용합니다.
PDF는 스트림별 압축 해제와 추출기 리소스에 각각 같은 크기를 지정합니다.
`--isolate`는 문서마다 추출 프로세스를 실행하고 파일 핸들과 출력 파이프를 사용합니다.
`--timeout-ms` 또는 `--max-extract-bytes`를 지정해도 격리가 적용됩니다. 부모는
기한이 지나거나 추출 JSON 응답이 바이트 상한(기본 128 MiB)을 넘으면 자식을 종료하고
회수합니다. 시간 예산은 파일 열기 전부터 응답 수신까지 계산합니다. 부모의 파일 열기,
헤더 판독, 프로세스 생성·회수, 응답 해석과 검색에 걸리는 시간은 추가될 수 있습니다.
Rust `extract`는 직접 호출하므로 작업 경계에서 기한을 확인합니다.

XML 깊이는 요소 수 예산 안에서 증가합니다. PDF 객체와 ZIP 디렉터리는 생성 후 개수를
확인합니다. 부모와 자식의 RSS는 별도로 증가하며 자식은 실행 계정의 권한을 가집니다.
신뢰할 수 없는 입력을 받는 서버는 OS의 메모리 제한과 파일·네트워크 접근 격리를 적용하세요.

ZIP은 메모리에서 읽고 경로 탈출과 중복 부품을 검사합니다. DTD를 거절하며 외부 관계,
매크로, 스크립트, 첨부 컨테이너를 실행하거나 가져오지 않습니다.

Rust에서는 `extract(id, bytes, &limits)`의 `Document.regions`를 순서대로 순회하며
`region.visit(&matcher, emit)`을 호출합니다. 영역마다 별도의 `SearchProgress`를 확인하세요.
