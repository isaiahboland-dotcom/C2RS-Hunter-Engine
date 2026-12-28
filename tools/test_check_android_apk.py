import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location('check_android_apk', Path(__file__).with_name('check_android_apk.py'))
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

APP_FILES = [
    'AndroidManifest.xml',
    'resources.arsc',
    'classes.dex',
    'lib/arm64-v8a/libc2_android.so',
    'META-INF/MANIFEST.MF',
    'META-INF/CERT.RSA',
]


class ApkContentTests(unittest.TestCase):
    def build(self, extra):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        path = Path(tmp.name) / 'app.apk'
        with zipfile.ZipFile(path, 'w') as z:
            for name in APP_FILES + extra:
                z.writestr(name, b'x')
        return str(path)

    def test_app_with_icon_and_previews_passes(self):
        apk = self.build([
            'res/drawable-nodpi-v4/ic_launcher_foreground.png',
            'res/mipmap-anydpi-v26/ic_launcher.xml',
            'res/mipmap-anydpi-v26/ic_launcher_round.xml',
            'assets/setting_previews.toml',
            'assets/setting_previews/blood_on.png',
            'assets/setting_previews/secret_radar_off.webp',
        ])
        self.assertEqual(check.problems(apk), [])

    def test_game_data_and_video_are_refused(self):
        apk = self.build([
            'game/HUNTDAT/ALLO.CAR',
            'assets/setting_previews/blood_on.mp4',
            'assets/setting_previews/Blood_On.png',
            'res/raw/notes.txt',
        ])
        found = check.problems(apk)
        for name in ('game/HUNTDAT/ALLO.CAR', 'blood_on.mp4', 'Blood_On.png', 'notes.txt'):
            self.assertTrue(any(name in p for p in found), name)
        self.assertEqual(len(found), 4)

    def test_missing_app_file_is_reported(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        short = Path(tmp.name) / 'short.apk'
        with zipfile.ZipFile(short, 'w') as z:
            z.writestr('classes.dex', b'x')
        self.assertIn('missing: AndroidManifest.xml', check.problems(str(short)))


if __name__ == '__main__':
    unittest.main()
