import importlib.util
from pathlib import Path
import struct
import tempfile
import unittest
import zlib

spec = importlib.util.spec_from_file_location('check_console_apps', Path(__file__).with_name('check_console_apps.py'))
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

STAMP = {'3ds': b'C2RS-APP:3ds:1.2.3;', 'wiiu': b'C2RS-APP:wiiu:1.2.3;'}
# What the apps' own code holds: the names of the files and formats they read.
CODE = b'code HUNTDAT/_RES.TXT HUNTDAT/AREAS/ C2PKpack.magic RIFF .c2pk characters weapons '


def threedsx(content=b'', romfs=b''):
    code = CODE + STAMP['3ds'] + content
    at = 44 + len(code)
    smdh = b'SMDH'.ljust(check.SMDH_LEN, b'\0')
    header = struct.pack('<4sHHIIIIIIIII', b'3DSX', 44, 8, 0, 0, len(code), 0, 0, 0, at, len(smdh),
                         at + len(smdh) if romfs else 0)
    return header + code + smdh + romfs


def elf(content=b''):
    return (b'\x7fELF\x01\x01'.ljust(16, b'\0') + struct.pack('<HH', 2, 40)).ljust(52, b'\0') + CODE + STAMP['3ds'] + content


def rpx(content=b'', stamp=STAMP['wiiu']):
    plain = CODE + stamp + content
    packed = struct.pack('>I', len(plain)) + zlib.compress(plain)
    head = b'\x7fELF\x01\x02'.ljust(16, b'\0') + struct.pack('>HH', 0xFE01, 20)
    head = head.ljust(0x20, b'\0') + struct.pack('>I', 0x34)
    head = head.ljust(0x2E, b'\0') + struct.pack('>HH', 40, 1)
    head = head.ljust(0x34, b'\0')
    return head + struct.pack('>6I', 0, 1, check.SHF_RPL_ZLIB, 0, 0x34 + 40, len(packed)).ljust(40, b'\0') + packed


class CheckConsoleApps(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.put('c2-3ds.3dsx', threedsx())
        self.put('c2-3ds.elf', elf())
        self.put('c2-wiiu-perf-probe.rpx', rpx())
        self.put(check.NOTICES, b'synthetic notices')

    def put(self, name, data):
        (self.root / name).write_bytes(data)

    def test_the_apps_alone_pass(self):
        self.assertEqual(check.problems(self.root), [])
        self.assertEqual(check.problems(self.root, '1.2.3'), [])

    def test_another_or_missing_file_is_refused(self):
        self.put('c2rs.c2pk', b'x')
        (self.root / 'HUNTDAT').mkdir()
        self.put('HUNTDAT/_RES.TXT', b'x')
        (self.root / check.NOTICES).unlink()
        self.assertEqual(check.problems(self.root), [
            'unexpected file: HUNTDAT/_RES.TXT', 'unexpected file: c2rs.c2pk',
            f'missing: {check.NOTICES}'])

    def test_data_inside_any_app_is_refused(self):
        for what, data in (
                ('pack', b'C2PK\x07\0\0\0'), ('model', b'Synthetic\0\0\0msc: 3\0'),
                ('WAV', b'RIFF\x24\0\0\0WAVEfmt '), ('Ogg', b'OggS\0\x02'),
                ('PNG', b'\x89PNG\r\n\x1a\n'), ('TGA', b'TRUEVISION-XFILE.\0'),
                ('zip', b'PK\x03\x04'), ('rules', b'weapons {\r\n  {\r\n name = ')):
            for name, make in (('c2-3ds.3dsx', threedsx), ('c2-3ds.elf', elf),
                               ('c2-wiiu-perf-probe.rpx', rpx)):
                with self.subTest(what=what, name=name):
                    good = (self.root / name).read_bytes()
                    self.put(name, make(data))
                    found = check.problems(self.root)
                    self.assertEqual(len(found), 1, found)
                    self.assertIn(what, found[0])
                    self.assertTrue(found[0].startswith(name))
                    self.put(name, good)

    def test_an_attached_romfs_is_refused(self):
        self.put('c2-3ds.3dsx', threedsx(romfs=b'data'))
        self.assertIn('RomFS', check.problems(self.root)[0])
        # Behind the block, without the header saying so.
        self.put('c2-3ds.3dsx', threedsx() + b'data')
        self.assertIn('RomFS', check.problems(self.root)[0])

    def test_an_app_too_large_for_code_alone_is_refused(self):
        for name, (_, limit) in check.APPS.items():
            self.assertIn('over the', check.app_problems(name, bytes(limit + 1))[0])

    def test_a_section_that_unpacks_too_far_is_refused(self):
        found = check.app_problems('c2-wiiu-perf-probe.rpx', rpx(bytes(check.MAX_UNPACKED)))
        self.assertIn('unpacks to more', found[0])

    def test_another_kind_of_file_is_refused(self):
        for name, data in (('c2-3ds.3dsx', elf()), ('c2-3ds.elf', rpx()),
                           ('c2-wiiu-perf-probe.rpx', elf()), ('c2-3ds.3dsx', b'3DSX'),
                           ('c2-3ds.elf', b'\x7fELF'), ('c2-wiiu-perf-probe.rpx', rpx()[:0x40])):
            with self.subTest(name=name, size=len(data)):
                self.assertTrue(check.app_problems(name, data))

    def test_an_app_of_another_version_is_refused(self):
        found = check.problems(self.root, '1.2.4')
        self.assertEqual(len(found), 3, found)
        self.assertIn('is version 1.2.3, not 1.2.4', found[0])
        self.put('c2-wiiu-perf-probe.rpx', rpx(stamp=b''))
        self.assertEqual(check.problems(self.root), ['c2-wiiu-perf-probe.rpx reports no version'])


if __name__ == '__main__':
    unittest.main()
