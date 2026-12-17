"""행 수가 맞아도 잘못된 범위, 분석, 좌표와 중복은 실패해야 한다."""
from copy import deepcopy
import unittest
from locations import boundaries, check, index, project, tokens
from mixed_cases import variants


class Locations(unittest.TestCase):
    def test_source_boundaries(self):
        for text in variants("걸었다"):
            cuts = boundaries("걸었다", text)
            self.assertEqual(list(cuts), [0, 3, 6, 9])
            self.assertEqual(cuts[9], len(text.encode()))
        self.assertEqual(boundaries("걸", "\uac70\u11af"), {0: 0, 3: 6})
        cases = {
            (0x1100, 0x1165, 0x11AF, 0xC5C8, 0xB2E4): (0, 15),
            (0xAC78, 0x110B, 0x1165, 0x11BB, 0xB2E4): (0, 15),
            (0xAC78, 0xC5C8, 0x1103, 0x1161): (0, 12),
            (0xAC70, 0x11AF, 0xC5B4, 0x11BB, 0xB2E4): (0, 15),
        }
        generated = {tuple(map(ord, text)): (0, len(text.encode())) for text in variants("걸었다")}
        for points, span in cases.items():
            self.assertEqual(generated[points], span)

    def test_wrong_results_are_rejected(self):
        text = "걸었다 걸었다"
        source = "걸었다 걸었다"
        span = {"token": {"start": 0, "end": 9}, "surface": "걸었다",
                "origins": [{"coordinates": {"prefinals": [
                    {"status": "exact", "range": {"start": 3, "end": 6}}]}}]}
        key = (1, "걷다", text)
        expected = project([[span]], boundaries(source, text), text)
        self.assertEqual(tokens(expected), [(0, 15)])
        # 같은 문자열의 두 번째 위치로 옮기거나 좌표만 제거해도 실패해야 한다.
        moved = deepcopy(expected)
        point = moved[0][0]["origins"][0]["coordinates"]["prefinals"][0]
        point["range"] = {"start": 19, "end": 28}
        removed = deepcopy(expected)
        removed[0][0]["origins"][0]["coordinates"]["prefinals"].clear()
        for wrong in [moved, removed, [[]], [expected[0]*2]]:
            with self.assertRaisesRegex(ValueError, "걷다"):
                check(key, expected, wrong)
        with self.assertRaisesRegex(ValueError, "실제"):
            check(key, [], tokens(expected))
        row = dict(line=1, text=text, spans=expected[0], absolute_byte_offset=0)
        for bad in [[row, row], [dict(row, line=2)]]:
            with self.assertRaisesRegex(ValueError, "예상 밖 출력"):
                index(bad, [text])


if __name__ == "__main__":
    unittest.main()
