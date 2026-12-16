# 문법 경계 평가

기준 c4b7e1e4427841d62be26388bfbf2f898a0f775a. PYTHONPATH에 boundary, grammar, precision을 이 순서로 지정한다.
20261201 kowiktionary pages-articles 원본을 target/boundary/kowiktionary.bz2에 두고 seal.py를 실행한다.
기존 본·개발·선주석·예비 및 새 위키 세 출처에서 한글 중복 키를 제거한다.
문서 ID의 boundary-c4b7e1e4/ SHA-256 앞자리로 선주석과 정밀도 문서를 분리한다.
선주석은 grammar/gold.py의 양·음성 원형표를 결과 관측 전에 어절과 결합한다.
지정 위치와 겹치는 정확 범위를 채점하고 범위가 틀리면 FP와 FN 모두 기록한다.
정밀도는 GRAMMAR_OUT=target/boundary/sealed로 grammar/sample.py를 사용한다.
기존 grammar-1302644/ 순위 함수로 전체 반환에 같은 순서를 부여하고 각 빌드의 앞 2,000건을 뽑는다.
질의는 기존 1,006개와 추가 8개다. 기존 질의의 새 문서와 추가 질의를 구분한다.

문법적으로 성립하는 경로와 정상 중의성은 인정하고, 충돌하는 경계와 틀린 반환 범위는 오류로 센다.
표기·문맥 부족과 미완료는 유보한다. 인정/전체가 목표 지표이며 오류와 유보를 모두 분모에 남긴다.
기존 판정을 변경하면 원판정과 별도 열에 기록한다. 영구 원장에는 원문 대신 문서 ID와 좌표·해시를 사용한다.
