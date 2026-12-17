# 릴리스와 전체 패키지 게시

정식 버전과 전체 패키지를 함께 게시할 때 저장소 루트에서 다음 명령을 한 번 실행합니다.
예시는 최신 안정판의 마이너 버전을 올립니다. 패치 릴리스에는 `bump=patch`를 사용합니다.

```sh
gh workflow run release.yml --ref main -f bump=minor -f prerelease=false -f publish_all=true
```

명령이 반환한 실행 링크에서 결과를 확인합니다. PR 생성과 머지 큐 등록에는
해당 저장소에 머지 권한이 있는 사용자의 `RELEASE_PR_TOKEN`을 사용합니다.
PR 검사와 머지 큐 검사를 통과한 커밋으로 태그와 GitHub Release를 만듭니다.
정식 버전의 PyPI 게시, 현재 사이트 배포, 전체 패키지 게시를 병렬로 진행합니다.
Release의 배포 작업 요약에 각 후속 실행 링크가 표시됩니다.

`publish_all` 기본값은 false입니다. 전체 게시를 선택하면 npm 두 패키지와
crates.io 일곱 패키지, Homebrew, Chocolatey, 버전별 문서를 게시합니다.
Chocolatey 공개 승인은 제출 이후 별도 심사입니다. RC는 `prerelease=true`와
`publish_all=false`로 실행합니다.

게시 후 PyPI와 npm은 최대 30회, 30초 간격으로 공개 반영을 다시 확인합니다.
실패하면 해당 실행의 실패 작업만 재시도합니다. Publish에서 일부 채널만 실패하면
요약에 연결된 Publish 실행에서 실패한 작업을 재실행합니다.
이미 태그가 생성된 버전을 복구할 때 새 Release 실행을 시작하면 다음 버전이 계산됩니다.

## Cargo 잠금

저장소 루트에서 `python3 tools/release/release.py check-locks`로 공개 패키지와
로컬 kfind 크레이트를 사용하는 독립 작업 공간의 잠금을 검사합니다.
잠금 불일치는 `python3 tools/release/release.py set-version "$(python3 tools/release/release.py current-version)"`으로
동기화합니다. 배포 워크플로도 같은 set-version에 배포할 버전을 전달합니다.

`python3 tools/release/rehearse.py 2.4.0`으로 현재 커밋에서 다른 버전으로의 변경을
연습합니다. 임시 체크아웃에서 두 번 실행해 차이를 대조하고 PostgreSQL 예제의 이전 잠금이
거절되는지 확인합니다. 복구 후 각 작업 공간을 잠금 상태로 빌드합니다.
로컬 크레이트를 참조하는 독립 작업 공간을 추가할 때 release.py의 LOCKFILE_MANIFESTS에도 등록합니다.
