// 사용자 제보와 16cb9ff7a의 specs/bindings.md에서 가져온 연속 원문.
// 같은 구의 직접 연결, 독립 문장 간 연결, 주제 소속이 모호한 연결을 분리한다.
export const sources = [
  {
    id: "user",
    text: "보낸 평가는 마감된 평가 목록에서 확인 가능",
    positive: [],
    ambiguous: ["n:평가 v:마감되다"],
    negative: [],
  },
  {
    id: "bindings-order",
    text: "불연속 원문 조각이 있는 분석을 우선한다. 동률에서는 원문 검색 순서를 적용한다.",
    positive: ["n:분석 v:우선하다", "n:순서 v:적용하다", "n:원문 n:조각"],
    negative: ["n:분석 v:적용하다", "n:조각 n:동률", "v:우선하다 n:검색"],
  },
  {
    id: "bindings-proof",
    text: "검증 정책을 담는다. 확인된 통사 구성은 판정에 사용한 근거와 원문의 조각을 포함한다.",
    positive: ["n:정책 v:담다", "v:사용하다 n:근거", "n:원문 n:조각"],
    negative: ["n:정책 n:구성", "v:담다 n:판정", "n:검증 v:확인되다"],
  },
  {
    id: "bindings-limit",
    text: "범위로 각 필드의 전체 일치와 진단을 구한다. 문서 제한은 일치한 행에만 적용한다.",
    positive: ["n:진단 v:구하다", "n:문서 n:제한", "v:일치하다 n:행"],
    negative: ["n:진단 n:제한", "v:구하다 n:행", "n:진단 v:적용하다"],
  },
  {
    id: "bindings-status",
    text: "페이지 중단과 후보 소진을 구분하고 미일치 필드에서도 관측한 불완전 상태를 보존한다. 전송 실패나 취소는 오류로 전달한다.",
    positive: ["n:소진 v:구분하다", "n:상태 v:보존하다", "n:전송 n:실패"],
    negative: ["n:상태 v:전달하다", "v:보존하다 n:취소", "n:상태 n:실패"],
  },
];
