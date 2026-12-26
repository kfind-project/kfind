// 표준국어대사전에서 앞 성분과 뒷동사의 분절을 확인한 표제어.
// 앞 성분은 연결형이 아니며 뒷동사를 질의할 때만 사용한다.
static LEXICAL_HEADS: [Compound; 10] = [
    Compound::headed("되", "되살다"), // 412869
    Compound::headed("막", "막살다"), // 107512
    Compound::headed("못", "못나다"), // 120523
    Compound::headed("못", "못살다"), // 119713
    Compound::headed("못", "못생기다"), // 119714
    Compound::headed("안잠", "안잠살다"), // 216012
    Compound::headed("잘", "잘나가다"), // 278027
    Compound::headed("잘", "잘나다"), // 476448
    Compound::headed("잘", "잘살다"), // 278300
    Compound::headed("잘", "잘생기다"), // 278301
];
