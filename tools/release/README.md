# 릴리스 버전과 Cargo 잠금

저장소 루트에서 `python3 tools/release/release.py check-locks`로 공개 패키지와
로컬 kfind 크레이트를 사용하는 독립 작업 공간의 잠금을 검사합니다.
잠금 불일치는 `python3 tools/release/release.py set-version "$(python3 tools/release/release.py current-version)"`으로
동기화합니다. 배포 워크플로도 같은 set-version에 배포할 버전을 전달합니다.

`python3 tools/release/rehearse.py 2.4.0`으로 현재 커밋에서 다른 버전으로의 변경을
연습합니다. 임시 체크아웃에서 두 번 실행해 차이를 대조하고 PostgreSQL 예제의 이전 잠금이
거절되는지 확인합니다. 복구 후 각 작업 공간을 잠금 상태로 빌드합니다.
로컬 크레이트를 참조하는 독립 작업 공간을 추가할 때 release.py의 LOCKFILE_MANIFESTS에도 등록합니다.
