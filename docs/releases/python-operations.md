# Python과 C SDK 배포 운영

## 배포 경계

PyPI 계정은 SeokminHong이며 배포명, import와 CLI는 모두 kfind입니다.
kfind-project/kfind의 Release가 결정한 SHA와 Cargo 버전으로 Native SDK를 호출합니다.
2.3.x는 기존 배포 경로를 사용합니다. 2.4.0부터 RC는 빌드와 검증까지 실행하고
정식 패치·마이너·메이저는 GitHub Release 성공 후 PyPI에 게시합니다.
`2.4.0-rc.1`의 wheel 버전은 `2.4.0rc1`입니다. ABI v1은 기존 심벌, 인자와 상태를 유지합니다.
호환성을 깨는 변경은 새 ABI 번호와 라이브러리 이름으로 배포합니다.

## 출시 전 확인

Native SDK의 수동 실행은 선택한 커밋에서 빌드와 설치만 검증합니다.
다섯 플랫폼의 wheel과 SDK, 라이선스, 자료 버전과 해시는 native-manifest.json에서 확인합니다.
패키지별 최소 OS는 테스트한 실행 환경과 바이너리의 요구 버전을 구분해 기록합니다.
PyPI [기본 한도](https://docs.pypi.org/project-management/storage-limits/)는 파일 100 MiB와
프로젝트 10 GiB입니다. 게시 전 남은 공간과 최초 프로젝트 생성 권한을 확인합니다.
프로젝트 페이지의 404는 이름 예약 여부를 판정하지 못합니다.

조직의 Actions Secret PYPI_TOKEN은 Release의 pypi 작업에서 공식
pypa/gh-action-pypi-publish 액션의 password에만 전달합니다. 사용자는 기본값
`__token__`입니다. 권한 오류가 발생하면 조직의 저장소 허용 범위와 PyPI의
첫 프로젝트 생성 또는 기존 프로젝트 업로드 권한을 오류 응답에 맞춰 확인합니다.

## 부분 게시 복구

GitHub Release와 PyPI 작업 상태를 각각 확인합니다. 게시가 중단되면 원래 실행의 실패한
작업만 재실행합니다. 태그가 가리키는 SHA와 공개 manifest가 보존된 internal-wheels와
일치해야 합니다. PyPI의 같은 이름과 SHA-256은 건너뛰고 누락 파일만 게시합니다.
다른 해시나 예상 밖의 파일이 있으면 중단합니다. 보존 기한이 지난 경우에는 원본을
복원할 수 있는지 확인합니다. 같은 버전으로 다시 빌드해 업로드하지 않습니다.

verify-pypi가 전체 파일과 해시를 대조하고 새 환경에 정확한 버전을 설치해 검색합니다.
인덱스 반영 중 404 또는 일부 파일만 보이면 공개 조회를 반복합니다. 예상 밖의 파일이나
해시 불일치는 즉시 실패합니다. 대기가 끝난 뒤에도 파일이 부족하면 검증 작업만 재실행합니다.
잘못된 버전은 PyPI 관리 화면에서 사유를
기록해 yank 처리하고 수정 버전을 새로 출시합니다.
