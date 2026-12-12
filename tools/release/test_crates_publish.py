import hashlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from crates_publish import PACKAGES, publish
from release import workspace_version


class CratesPublishTest(unittest.TestCase):
    version = workspace_version()

    def test_partial_publish_only_uploads_missing_packages(self):
        checksum = hashlib.sha256(b"verified package").hexdigest()
        registered = {PACKAGES[0]: {"cksum": checksum, "yanked": False}}
        with (
            patch("crates_publish.stage_workspace"),
            patch("crates_publish.cargo", side_effect=self.packages) as cargo,
            patch("crates_publish.index_version", side_effect=lambda name, _: registered.get(name)),
        ):
            publish(self.version, None, True)
        self.assertEqual(cargo.call_args.args[1:], ("publish", PACKAGES[1:]))

    def test_different_or_yanked_version_stops_before_publishing(self):
        checksum = hashlib.sha256(b"verified package").hexdigest()
        for registered in ({"cksum": "other", "yanked": False}, {"cksum": checksum, "yanked": True}):
            with (
                self.subTest(registered=registered),
                patch("crates_publish.stage_workspace"),
                patch("crates_publish.cargo", side_effect=self.packages) as cargo,
                patch("crates_publish.index_version", return_value=registered),
            ):
                with self.assertRaisesRegex(ValueError, "different checksum or is yanked"):
                    publish(self.version, None, True)
            self.assertEqual(cargo.call_count, 1)

    def test_verification_only_exports_the_archives(self):
        with (
            tempfile.TemporaryDirectory() as directory,
            patch("crates_publish.stage_workspace"),
            patch("crates_publish.cargo", side_effect=self.packages) as cargo,
            patch("crates_publish.index_version") as index,
        ):
            output = Path(directory)
            publish(self.version, output, False)
            self.assertEqual(len(list(output.glob("*.crate"))), len(PACKAGES))
        index.assert_not_called()
        self.assertEqual(cargo.call_count, 1)

    def packages(self, directory, command, names):
        if command == "package":
            target = directory / "target" / "package"
            target.mkdir(parents=True)
            for name in names:
                (target / f"{name}-{self.version}.crate").write_bytes(b"verified package")
