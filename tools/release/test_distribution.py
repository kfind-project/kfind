"""Exercise the release handoff without dispatching real workflows."""

import os
from pathlib import Path
import subprocess
import tempfile
import textwrap
import unittest


WORKFLOW = Path(__file__).resolve().parents[2] / ".github/workflows/release.yml"


class DistributionTest(unittest.TestCase):
    def dispatch(self, workflow, *, child_status=0, run_id="321"):
        step = WORKFLOW.read_text().split("- name: Dispatch and verify distribution\n", 1)[1]
        script = textwrap.dedent(step.split("        run: |\n", 1)[1].split("\n  pypi:", 1)[0])
        mock = """
gh() {
  echo "$@" >&2
  if [[ $1 == api ]]; then echo "$RUN_ID"; else return "$CHILD_STATUS"; fi
}
"""
        with tempfile.TemporaryDirectory() as temp:
            summary = Path(temp) / "summary"
            result = subprocess.run(
                ["bash", "-eo", "pipefail", "-c", mock + script],
                env=os.environ | {
                    "GITHUB_REPOSITORY": "owner/repo",
                    "GITHUB_SERVER_URL": "https://github.com",
                    "GITHUB_STEP_SUMMARY": str(summary),
                    "WORKFLOW": workflow,
                    "VERSION": "2.4.0",
                    "CHILD_STATUS": str(child_status),
                    "RUN_ID": run_id,
                },
                capture_output=True,
                text=True,
            )
            if run_id == "321":
                self.assertIn("owner/repo/actions/runs/321", summary.read_text())
            return result

    def test_publishes_exact_version_and_waits_for_returned_run(self):
        result = self.dispatch("publish")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("publish.yml/dispatches", result.stderr)
        self.assertIn("inputs[version]=2.4.0", result.stderr)
        self.assertIn("inputs[dry_run]=false", result.stderr)
        for name in ("npm", "chocolatey", "crates_io", "documentation", "homebrew"):
            self.assertIn(f"inputs[{name}]=true", result.stderr)
        self.assertIn("run watch 321", result.stderr)
        self.assertIn("--exit-status", result.stderr)

    def test_site_has_no_package_options_and_propagates_failure(self):
        result = self.dispatch("pages", child_status=1)
        self.assertEqual(result.returncode, 1)
        self.assertIn("pages.yml/dispatches", result.stderr)
        self.assertNotIn("inputs[", result.stderr)

    def test_missing_id_never_selects_another_run(self):
        result = self.dispatch("publish", run_id="null")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("::error::", result.stdout)
        self.assertNotIn("run watch", result.stderr)
