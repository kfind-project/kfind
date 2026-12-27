import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from adverb_table import TABLE, generate, render


class AdverbTableTest(unittest.TestCase):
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
