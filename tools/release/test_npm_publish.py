"""Exercise the Publish workflow's npm step with an isolated registry substitute."""

import gzip
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import textwrap
import unittest


WORKFLOW = Path(__file__).resolve().parents[2] / ".github/workflows/publish.yml"
MOCK_REGISTRY = r"""
sleep() { :; }
curl() {
  local package=${!#} file=$4 latest=
  package=${package##*/}
  package=${package/\%2f/\/}
  local name=${package##*/}
  if [[ "$package" == "$ERROR_PACKAGE" ]]; then
    case "$ERROR_CODE" in
      E401) printf 401 ;;
      E403) printf 403 ;;
      ECONNRESET) return 56 ;;
    esac
    return
  fi
  if [[ "$name" == contextual && ! -e contextual.published && "$NEW_PACKAGE" == true ]]; then
    printf 404
    return
  fi
  [[ "$name" != kfind ]] || latest=1.1.0
  local tags
  tags=$(jq -cn --arg latest "$latest" \
    'if $latest == "" then {} else {latest:$latest,next:"2.0.0-rc.1"} end')
  if [[ -e "$name.published" ]]; then
    local tag=latest
    [[ "$PRERELEASE" != true ]] || tag=next
    [[ "$name" != "$WRONG_TAG" ]] || tag=latest
    tags=$(jq -c --arg tag "$tag" --arg version "$VERSION" '.[$tag]=$version' <<<"$tags")
  fi
  jq -cn --arg name "$package" --argjson tags "$tags" '{name:$name,"dist-tags":$tags}' > "$file"
  printf 200
}
npm() {
  case "$1" in
    publish)
      [[ "${NODE_AUTH_TOKEN:-}" == "$NPM_PUBLISH_TOKEN" ]] || return 98
      local file=$2 tag=${!#}
      local package
      package=$(tar -xOf "$file" package/package.json | jq -r .name)
      printf '%s %s\n' "$package" "$tag" >> calls
      if [[ "$package" == "$FAIL_PUBLISH" ]]; then
        echo 'E403 mock publish permission' >&2
        return 1
      fi
      touch "${package##*/}.published"
      ;;
    view)
      [[ "${NODE_AUTH_TOKEN:-}" != release-npm-test ]] || return 98
      local package=${3%@"$VERSION"}
      local name=${package##*/}
      case "$4" in
        version)
          if [[ ! -e "$name.published" ]]; then
            echo '{"error":{"code":"E404"}}'
            return 1
          fi
          if [[ "$name" == "$DELAYS" ]] && [[ $(wc -l < "$name.published") -lt "$DELAY_COUNT" ]]; then
            echo waiting >> "$name.published"
            echo '{"error":{"code":"E404"}}'
            return 1
          fi
          local file="dist/npm/kfind-$name-$VERSION.tgz" sha integrity
          sha=$(sha1sum "$file" | awk '{print $1}')
          integrity="sha512-$(openssl dgst -sha512 -binary "$file" | openssl base64 -A)"
          [[ "$name" != "$DIFFERENT" ]] || sha=different
          jq -cn --arg version "$VERSION" --arg sha "$sha" --arg integrity "$integrity" \
            '{version:$version,"dist.shasum":$sha,"dist.integrity":$integrity}'
          ;;
        *) return 99 ;;
      esac
      ;;
    *) return 99 ;;
  esac
}
"""


class NpmPublishTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        (self.directory / "packages/contextual").mkdir(parents=True)
        (self.directory / "packages/contextual/package.json").touch()
        (self.directory / "dist/npm").mkdir(parents=True)
        step = WORKFLOW.read_text().split("- name: Publish the verified npm tarballs\n", 1)[1]
        self.script = textwrap.dedent(
            step.split("        run: |\n", 1)[1].split("      - name:", 1)[0]
        )

    def run_publish(self, *, prerelease=False, **scenario):
        version = "2.0.0-rc.2" if prerelease else "2.0.0"
        for name in ("kfind", "contextual"):
            metadata = json.dumps({"name": f"@kfind/{name}", "version": version}).encode()
            path = self.directory / f"dist/npm/kfind-{name}-{version}.tgz"
            tar_bytes = io.BytesIO()
            with tarfile.open(fileobj=tar_bytes, mode="w") as archive:
                info = tarfile.TarInfo("package/package.json")
                info.size = len(metadata)
                archive.addfile(info, io.BytesIO(metadata))
            path.write_bytes(gzip.compress(tar_bytes.getvalue(), mtime=0))
        environment = os.environ | {
            "VERSION": version, "PRERELEASE": str(prerelease).lower(),
            "NEW_PACKAGE": "true", "ERROR_CODE": "", "ERROR_PACKAGE": "",
            "DIFFERENT": "", "DELAYS": "", "FAIL_PUBLISH": "", "WRONG_TAG": "",
            "NPM_PUBLISH_TOKEN": "", "DELAY_COUNT": "1",
        } | scenario
        return subprocess.run(
            ["bash", "-e", "-o", "pipefail", "-c", MOCK_REGISTRY + self.script],
            cwd=self.directory, env=environment, text=True, capture_output=True, check=False,
        )

    def calls(self):
        path = self.directory / "calls"
        return path.read_text().splitlines() if path.exists() else []

    def test_new_and_existing_packages_with_propagation_delay(self):
        result = self.run_publish(DELAYS="contextual")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Waiting for @kfind/contextual", result.stdout)
        self.assertEqual(self.calls(), ["@kfind/kfind latest", "@kfind/contextual latest"])

    def test_first_publish_token_is_available_only_to_publish(self):
        result = self.run_publish(NPM_PUBLISH_TOKEN="release-npm-test")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), ["@kfind/kfind latest", "@kfind/contextual latest"])

    def test_delayed_core_does_not_repeat_or_block_contextual_upload(self):
        result = self.run_publish(DELAYS="kfind", DELAY_COUNT="20")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), ["@kfind/kfind latest", "@kfind/contextual latest"])
        self.assertEqual(result.stdout.count("Waiting for @kfind/kfind"), 20)

    def test_unavailable_core_reports_failure_after_both_uploads(self):
        result = self.run_publish(DELAYS="kfind", DELAY_COUNT="40")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("::error::npm", result.stdout)
        self.assertEqual(self.calls(), ["@kfind/kfind latest", "@kfind/contextual latest"])

    def test_contextual_hash_mismatch_stops_before_core_upload(self):
        (self.directory / "contextual.published").touch()
        result = self.run_publish(DIFFERENT="contextual")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("different tarball bytes", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_registered_placeholder_can_publish_stable_and_rerun(self):
        # A staged bootstrap has a packument with an empty dist-tag map and no 2.0.0.
        for _ in range(2):
            result = self.run_publish(NEW_PACKAGE="false")
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), ["@kfind/kfind latest", "@kfind/contextual latest"])

    def test_partial_publish_can_resume_using_immutable_tarballs(self):
        result = self.run_publish(prerelease=True, FAIL_PUBLISH="@kfind/contextual")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("E403 mock publish permission", result.stderr)
        result = self.run_publish(prerelease=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), [
            "@kfind/kfind next", "@kfind/contextual next", "@kfind/contextual next",
        ])

    def test_existing_version_with_different_bytes_fails(self):
        (self.directory / "kfind.published").touch()
        result = self.run_publish(DIFFERENT="kfind")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("published with different tarball bytes", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_initial_auth_and_network_errors_stop_before_publish(self):
        for code in ("E401", "E403", "ECONNRESET"):
            with self.subTest(code=code):
                result = self.run_publish(ERROR_PACKAGE="@kfind/contextual", ERROR_CODE=code)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("Could not look up @kfind/contextual", result.stderr)
                self.assertEqual(self.calls(), [])

    def test_prerelease_linked_to_latest_stops_before_publish(self):
        (self.directory / "contextual.published").touch()
        result = self.run_publish(prerelease=True, WRONG_TAG="contextual")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("already linked to latest", result.stderr)
        self.assertEqual(self.calls(), [])


if __name__ == "__main__":
    unittest.main()
