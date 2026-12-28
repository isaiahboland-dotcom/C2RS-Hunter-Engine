import importlib.util
import os
from pathlib import Path
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location('check_android_apk', Path(__file__).with_name('check_android_apk.py'))
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


def make(files, stored=("lib/arm64-v8a/libc2_android.so",)):
    d = tempfile.mkdtemp()
    p = os.path.join(d, "t.apk")
    with zipfile.ZipFile(p, "w") as z:
        for n in files:
            z.writestr(n, b"x", compress_type=zipfile.ZIP_STORED if n in stored else zipfile.ZIP_DEFLATED)
    return p


ICON = [
    "res/drawable-nodpi-v4/ic_launcher_foreground.png",
    "res/mipmap-anydpi-v26/ic_launcher.xml",
    "res/mipmap-anydpi-v26/ic_launcher_round.xml",
]

GOOD = [
    "AndroidManifest.xml",
    "resources.arsc",
    "classes.dex",
    "lib/arm64-v8a/libc2_android.so",
    "META-INF/KEY.SF",
    "META-INF/KEY.RSA",
    "assets/setting_previews.toml",
] + ICON


class CheckAndroidApk(unittest.TestCase):
    def test_the_app_alone_passes(self):
        self.assertEqual(check.problems(make(GOOD)), [])

    def test_game_data_is_refused(self):
        found = check.problems(make(GOOD + ["assets/game/HUNTDAT/AREA1.MAP"]))
        self.assertTrue(any("unexpected" in p for p in found))

    def test_setting_preview_media_passes(self):
        found = check.problems(make(GOOD + ["assets/setting_previews/night_vision_on.png",
                                           "assets/setting_previews/secret_radar_off.webp"]))
        self.assertEqual(found, [])

    def test_a_missing_preview_manifest_is_refused(self):
        found = check.problems(make([n for n in GOOD if n != "assets/setting_previews.toml"]))
        self.assertEqual(found, ["missing: assets/setting_previews.toml"])

    def test_a_missing_launcher_icon_is_refused(self):
        for name in ICON:
            with self.subTest(name=name):
                found = check.problems(make([n for n in GOOD if n != name]))
                self.assertEqual(found, [f"missing: {name}"])

    def test_other_launcher_resources_are_refused(self):
        for name in ("res/drawable-nodpi-v4/ic_launcher_foreground.webp",
                     "res/drawable-nodpi/ic_launcher_foreground.png",
                     "res/mipmap-anydpi-v26/ic_launcher.png",
                     "res/mipmap-anydpi-v26/ic_launcher_background.xml",
                     "res/values/ic_launcher_background.xml"):
            with self.subTest(name=name):
                self.assertEqual(check.problems(make(GOOD + [name])),
                                 [f"unexpected file in the APK: {name}"])

    def test_other_assets_are_refused(self):
        for name in ("assets/setting_previews/x.car", "assets/setting_previews/x.mp4",
                     "assets/setting_previews/sub/x.png", "assets/setting_previews/X.png",
                     "assets/setting_previews/x.png.car", "assets/other.png",
                     "assets/other.toml"):
            with self.subTest(name=name):
                self.assertEqual(check.problems(make(GOOD + [name])),
                                 [f"unexpected file in the APK: {name}"])

    def test_a_missing_app_file_is_reported(self):
        self.assertIn("missing: AndroidManifest.xml", check.problems(make(["classes.dex"])))

    def test_an_unsigned_or_compressed_library_is_refused(self):
        self.assertTrue(any("signed" in p for p in check.problems(make(GOOD[:4]))))
        self.assertTrue(any("stored" in p for p in check.problems(make(GOOD, stored=()))))


if __name__ == "__main__":
    unittest.main()
