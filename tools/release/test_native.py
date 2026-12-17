import unittest
from unittest.mock import patch
from urllib.error import HTTPError

from native_manifest import missing, pending_wheels, version_info


class NativeRelease(unittest.TestCase):
    @patch("native_manifest.sleep")
    @patch("native_manifest.published_wheels")
    def test_wait_for_complete_index_only_after_upload(self, lookup, sleep):
        files = {"linux": "aa", "mac": "bb"}
        lookup.side_effect = [{}, {}, {"linux": "aa"}, files]
        self.assertEqual(pending_wheels("2.4.0", files, False), ["linux", "mac"])
        sleep.assert_not_called()
        self.assertEqual(pending_wheels("2.4.0", files, True), [])
        self.assertEqual(sleep.call_count, 2)

    @patch("native_manifest.sleep")
    @patch("native_manifest.urlopen")
    def test_unpublished_version_exhausts_wait(self, request, sleep):
        request.side_effect = HTTPError("test", 404, "pending", {}, None)
        with self.assertRaisesRegex(ValueError, "missing wheels.*linux"):
            pending_wheels("2.4.0", {"linux": "aa"}, True)
        self.assertEqual(sleep.call_count, 30)

    @patch("native_manifest.sleep")
    @patch("native_manifest.published_wheels", return_value={"mac": "different"})
    def test_mismatch_is_terminal_during_propagation(self, lookup, sleep):
        with self.assertRaisesRegex(ValueError, "digest"):
            pending_wheels("2.4.0", {"mac": "bb"}, True)
        sleep.assert_not_called()

    def test_policy(self):
        self.assertEqual(version_info("2.3.9"), (False, "2.3.9", True))
        self.assertEqual(version_info("2.4.0-rc.1"), (True, "2.4.0rc1", False))
        for version in ("2.4.0", "2.4.1", "2.5.0", "3.0.0"):
            self.assertEqual(version_info(version), (True, version, True))

    def test_partial_upload(self):
        files = {"linux": "aa", "mac": "bb"}
        self.assertEqual(missing(files, {"mac": "bb"}), ["linux"])
        self.assertEqual(missing(files, files), [])
        with self.assertRaisesRegex(ValueError, "digest"):
            missing(files, {"mac": "cc"})
        with self.assertRaisesRegex(ValueError, "unexpected"):
            missing(files, {"win": "bb"})
