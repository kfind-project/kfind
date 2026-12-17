#!/usr/bin/env bash
set -euo pipefail
probe=$1
data=$2
check() {
  local output
  output=$("$probe" "$data" "v:$1" "$2" "$3" 128)
  grep -F 'truncated=false' <<<"$output"
  grep -F "$4" <<<"$output" | grep -F "included=$5"
}
check 치다 가르쳤다 6 'BareStemJunction, analysis: 6..12, evidence: 0..12' false
check 추다 맞추는 3 'BareStemJunction, analysis: 3..9, evidence: 0..9' false
check 채다 '버튼을 누른 채 여러 타일을 선택합니다.' 17 'FiniteVerbInDependentNounPhrase, analysis: 17..20, evidence: 0..20' false
check 채다 '누른 채' 7 'competition=Unresolved' true
check 치다 쳤다 0 'policy=true' true
check 추다 추는 0 'policy=true' true
check 채다 챘다 0 'policy=true' true
"$probe" "$data" v:치다 쳤다 0 1 | grep -F 'truncated=true'
