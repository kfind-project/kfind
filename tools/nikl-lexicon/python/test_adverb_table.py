import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from adverb_table import ORDER, TABLE, generate, render


class AdverbTableTest(unittest.TestCase):
    def test_mask_capacity(self):
        rows = [("가득", "하다", "VA", "stdict:386425>1028", "accepted")]
        # 한 바이트로 표현할 수 없는 아홉 번째 조합은 생성을 거절한다.
        with patch.dict(ORDER, {("시험", "VV"): "TEST", ("시험", "VA"): "TEST_VA"}):
            with self.assertRaisesRegex(ValueError, "8비트"):
                render(rows)

    def test_doeda_keeps_the_predicate_part_of_speech(self):
        rows = [
            ("그릇", "되다", "VV", "stdict:43574>43636", "accepted"),
            ("한갓", "되다", "VA", "stdict:504751>363612", "accepted"),
            ("한갓", "되다", "VA", "krdict:84090>84087", "accepted"),
        ]
        result = render(rows).decode()
        self.assertIn('masks: &[4, 8]', result)
        self.assertIn('&[&DOEDA],', result)
        self.assertIn('&[&DOEDA_ADJECTIVE],', result)
        self.assertEqual(result, render(rows[:-1]).decode())
        self.assertNotIn("한갓", render(rows[:1]).decode())

    def test_utf8_prefix_ranges(self):
        # 각과 가는 접두 바이트가 같고, 비어 있는 중간 구간은 다음 어기 위치를 가리킨다.
        rows = [(word, "하다", "VV", "stdict:1>2", "accepted") for word in ("힣", "걀", "각", "가")]
        result = render(rows).decode()
        self.assertIn("starts: [0, 2, 3, 3,", result)
        self.assertIn("3, 3, 4],", result)

    def test_prefix_masks_keep_distinct_lengths_and_shared_bits(self):
        rows = [(word, "하다", "VV", "stdict:1>2", "accepted") for word in ("가", "가가", "갃", "걀")]
        # 가가와 갃은 같은 비트를 쓴다. 한 어기를 철회해도 다른 어기의 비트는 남는다.
        masks = "ends: [[72, 0, 0, 0], [8, 0, 0, 0], [0, 0, 0, 0],"
        self.assertIn(masks, render(rows).decode())
        self.assertIn(masks, render(rows[:1] + rows[2:]).decode())

    def test_middle_syllable_separates_equal_ends(self):
        # 첫 음절과 길이, 끝 음절이 같은 어기도 둘째 음절에 따라 구간이 갈린다.
        rows = [(word, "하다", "VV", "stdict:1>2", "accepted") for word in ("가가가", "가파가")]
        self.assertIn("ends: [[512, 0, 0, 512],", render(rows).decode())
        self.assertIn("ends: [[512, 0, 0, 0],", render(rows[:1]).decode())

    def test_order_and_withdrawal(self):
        rows = [
            ("갸웃", "하다", "VA", "stdict:390430>393264.81839", "accepted"),
            ("갸웃", "거리다", "VV", "stdict:390430>11380", "accepted"),
            ("가까이", "하다", "VV", "stdict:387496>756", "accepted"),
            ("가까이", "하다", "VV", "krdict:62494>28056", "accepted"),
        ]
        result = render(rows)
        self.assertEqual(result, render(reversed(rows)))
        self.assertEqual(result, render(rows[:-1]))
        self.assertNotIn("가까이", render(rows[:-2]).decode())
        self.assertIn("&GEORIDA, &HA_ADJECTIVE", result.decode())

    def test_invalid_evidence(self):
        row = ["가득", "하다", "VA", "stdict:386425>1028", "accepted"]
        # 비정규 어기와 미승인 근거가 배포 표에 섞이지 않는지 확인한다.
        for index, value in enumerate(["가득", "거리다", "NNG", "", "rejected"]):
            invalid = row.copy()
            invalid[index] = value
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "3행"):
                render([row, invalid])
        with self.assertRaisesRegex(ValueError, "중복"):
            render([row, row])

    def test_stale_table(self):
        with TemporaryDirectory() as folder:
            target = Path(folder) / "table.rs"
            generate(TABLE, target, False)
            generate(TABLE, target, True)
            # 수동 편집을 검사할 때 해당 파일을 덮어쓰지 않아야 한다.
            target.write_bytes(b"stale")
            with self.assertRaisesRegex(ValueError, "다시 생성"):
                generate(TABLE, target, True)
            self.assertEqual(target.read_bytes(), b"stale")
