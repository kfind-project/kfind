import unittest
from native_manifest import missing, version_info


class NativeRelease(unittest.TestCase):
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
