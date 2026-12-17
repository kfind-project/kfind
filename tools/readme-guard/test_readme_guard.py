from __future__ import annotations

import unittest
from pathlib import Path

from readme_guard import check_readme, check_repository


REPOSITORY = Path(__file__).resolve().parents[2]


class ReadmeGuardTest(unittest.TestCase):
    def test_decision_links_keep_dates_out_of_visible_text(self) -> None:
        path = Path("docs/decisions/README.md")
        link = "[검색 계약](2026-12-02-recall-first-search.md)"
        self.assertEqual(check_readme(path, link), [])
        for text in ("2026-12-02 " + link, "[2026-12-02](record.md)", link + " 2026-12-02"):
            self.assertEqual([v.reason for v in check_readme(path, text)], ["dated history"])

    def test_repository_readmes_contain_no_work_history(self) -> None:
        self.assertEqual(check_repository(REPOSITORY), [])

    def test_rejects_dated_benchmark_result(self) -> None:
        text = (
            "# 벤치마크\n\n"
            "2026-07-15 고정 50 Hz PTY benchmark에서 300회 이동은 "
            "scroll frame 121회로 59.7% 줄었습니다.\n"
        )

        violations = check_readme(Path("docs/benchmarks/README.md"), text)

        self.assertEqual(
            {violation.reason for violation in violations},
            {"dated history", "work-log wording"},
        )

    def test_rejects_root_benchmark_snapshot_table(self) -> None:
        text = "# kfind\n\n## 벤치마크\n\n| 결과 | 값 |\n| --- | --- |\n"

        violations = check_readme(Path("README.md"), text)

        self.assertEqual(
            [violation.reason for violation in violations],
            ["benchmark result table"],
        )

    def test_allows_fixture_provenance_revision(self) -> None:
        text = "- Source revision `349481e` is checksum-pinned.\n"

        self.assertEqual(check_readme(Path("data/fixtures/README.md"), text), [])


if __name__ == "__main__":
    unittest.main()
