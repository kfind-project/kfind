# 기술 문서 검색 범위 검수지

Kubernetes 문서 기여자의 [한국어 문서](https://github.com/kubernetes/website)에서
저자가 수정한 표기 주변을 발췌했다. [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)으로
공개된 [문서의 이용 조건](https://github.com/kubernetes/website/blob/main/LICENSE)을 따른다.
문맥을 줄이고 질의와 행 번호를 붙였다. 같은 출처가 기존 기술 문서 성능 시험에 쓰였다.
검수와 개발에 사용하며 독립 평가에서는 제외한다.

원문만 읽고 질의의 성분과 조사 범위를 UTF-8 바이트 반개구간으로 표시한다.
복수 분석이 가능하면 각 분석의 근거와 범위를 쓴다. 범위를 결정하기에 문맥이
부족하면 미판정으로 남긴다. 문서 ID와 판정만 별도 파일로 제출한다.

| ID | 질의 | 원문 |
| --- | --- | --- |
| K1 | 셧다운 | Windows 그레이스풀 노드 셧다운는 취소할 수 없다. |
| K2 | 직무 | 관리자 직무을 수행할 수 있는 |
| K3 | 파이널라이저 | 연관된 파이널라이저을 삭제한다. |
| K4 | 리소스 | 대상 리소소를 삭제하기 전에 |
| K5 | 인프라스트럭처 | 인프라스트럭쳐를 배포하는 인간 오퍼레이터의 역할을 |

```json
{"id":"K1","core":[],"token":[],"fragments":[],"edits":[],"reason":"","review":"pending"}
```

## 원문 식별자

교정 이력에서 변경한 파일의 Git blob과 변경 전 행으로 원문을 확인할 수 있다.
검수 결과를 제출한 뒤 이력과 대조한다.

| ID | 문서 | 교정본 blob |
| --- | --- | --- |
| K1 | [노드 종료](https://github.com/kubernetes/website/pull/58077/files) | ab635b777351789d71cb3f492e0fb9c65a322e66 |
| K2 | [교육](https://github.com/kubernetes/website/pull/53621/files) | ced89d0ce475f58577866d3754cb6d74b75d87fc |
| K3·K4 | [파이널라이저](https://github.com/kubernetes/website/pull/53134/files) | ceac464451abd4a39574cf250a5c2c616a031b43 |
| K5 | [확장](https://github.com/kubernetes/website/pull/44363/files) | ae39f9670c16f255e4a03f2395414b7ec127200a |
