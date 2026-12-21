// 단독 aux: 질의에서 MeCab의 VX 어간과 같은 품사의 활용이 함께 확인되는 경우.
&[
    // mecab-ko-dic 2.1.1-20180720 VX.csv:10, Inflect.csv:3542 그래(그렇/VX+ㅕ/EC).
    // 한글 맞춤법 제18항 해설의 그렇다 → 그래.
    ("그렇다", LexicalAlternation::DropH),
]
