#!/usr/bin/env python3
"""Checks the 3DS and Wii U apps of a release hold no game or mod data (docs/DEVELOPMENT.md section 2).

    python3 -I tools/check_console_apps.py DIR [--version X.Y.Z]

DIR holds exactly c2-3ds.3dsx, c2-3ds.elf, c2-wiiu-perf-probe.rpx and their
license notices. Each app must be the kind of file it is named as, without an
attached RomFS, under its size limit (far below any pack or area), and hold
none of the marks of a pack, a game file or a media file. The apps name game
paths (HUNTDAT/_RES.TXT and so on) because they read them, so a path alone is
not a sign of game data. With --version, the version each app reports must be
that one.
"""
import argparse
from pathlib import Path
import re
import struct
import sys
import zlib

NOTICES = 'THIRD-PARTY-NOTICES-CONSOLES.txt'
MIB = 1 << 20
# Each app, its platform in the version stamp and its largest size.
APPS = {
    'c2-3ds.3dsx': ('3ds', 8 * MIB),
    'c2-3ds.elf': ('3ds', 12 * MIB),
    'c2-wiiu-perf-probe.rpx': ('wiiu', 6 * MIB),
}
# More than the Wii U app's sections unpacked.
MAX_UNPACKED = 16 * MIB
SMDH_LEN = 0x36C0
SHF_RPL_ZLIB = 0x08000000
SHT_NOBITS = 8
# What only data has. The names of these formats are in the code; the header
# bytes after them are not.
MARKS = {
    # The magic, then a little-endian version.
    'a cooked pack (.c2pk)': re.compile(rb'C2PK[\x01-\xff]\0\0\0'),
    # A model's name field, then its author's stamp.
    'a game model (.CAR)': re.compile(rb'\0msc: \d'),
    'a WAV sound': re.compile(rb'RIFF.{4}WAVE', re.DOTALL),
    'an Ogg sound': re.compile(rb'OggS\0'),
    'a PNG picture': re.compile(rb'\x89PNG\r\n\x1a\n'),
    'a TGA picture': re.compile(rb'TRUEVISION-XFILE'),
    'a zip archive or APK': re.compile(rb'PK\x03\x04'),
    # _RES.TXT's sections.
    'a game rules file': re.compile(rb'(?i)\b(characters|weapons)\s*\{\s*\{'),
}
STAMP = re.compile(rb'C2RS-APP:(\w+):([0-9A-Za-z.+-]+);')


def check_3dsx(data):
    if data[:4] != b'3DSX' or len(data) < 44:
        return ['is not a .3dsx']
    header, = struct.unpack_from('<H', data, 4)
    if header < 44:
        return ['has no title block']
    at, size, romfs = struct.unpack_from('<III', data, 32)
    out = []
    if size != SMDH_LEN or data[at:at + 4] != b'SMDH':
        out.append('has no whole title block')
    if romfs or at + size != len(data):
        out.append('has data after its title block (a RomFS)')
    return out


def check_elf(data):
    # 32-bit, little-endian, a program for ARM.
    if data[:6] != b'\x7fELF\x01\x01' or struct.unpack_from('<HH', data, 16) != (2, 40):
        return ['is not a 3DS .elf']
    return []


def unpack_rpx(data):
    """The sections of a .rpx, which are stored compressed; ValueError if it is not one."""
    try:
        if data[:6] != b'\x7fELF\x01\x02' or struct.unpack_from('>HH', data, 16) != (0xFE01, 20):
            raise ValueError('is not a Wii U .rpx')
        table, = struct.unpack_from('>I', data, 0x20)
        entry, count = struct.unpack_from('>HH', data, 0x2E)
        sections, total = [], 0
        for i in range(count):
            _, kind, flags, _, at, size = struct.unpack_from('>6I', data, table + i * entry)
            if kind == SHT_NOBITS or not size:
                continue
            section = data[at:at + size]
            if flags & SHF_RPL_ZLIB:
                # Four bytes of unpacked size first.
                section = zlib.decompressobj().decompress(section[4:], MAX_UNPACKED - total + 1)
            total += len(section)
            if total > MAX_UNPACKED:
                raise ValueError(f'unpacks to more than {MAX_UNPACKED} bytes')
            sections.append(section)
    except (struct.error, zlib.error) as error:
        raise ValueError(f'is a damaged .rpx ({error})') from error
    return b'\0'.join(sections)


def app_problems(name, data, version=None):
    platform, limit = APPS[name]
    if len(data) > limit:
        return [f'{name} is {len(data)} bytes, over the {limit} limit']
    out = []
    if name.endswith('.rpx'):
        try:
            data = unpack_rpx(data)
        except ValueError as error:
            return [f'{name} {error}']
    else:
        out += (check_3dsx if name.endswith('.3dsx') else check_elf)(data) if len(data) > 52 else ['is cut short']
    out += [f'holds {what}' for what, mark in MARKS.items() if mark.search(data)]
    stamps = {v.decode() for p, v in STAMP.findall(data) if p.decode() == platform}
    if not stamps:
        out.append('reports no version')
    elif version and stamps != {version}:
        out.append(f'is version {", ".join(sorted(stamps))}, not {version}')
    return [f'{name} {problem}' for problem in out]


def problems(folder, version=None):
    folder = Path(folder)
    names = {path.relative_to(folder).as_posix() for path in folder.rglob('*') if not path.is_dir()}
    wanted = {*APPS, NOTICES}
    out = [f'unexpected file: {name}' for name in sorted(names - wanted)]
    out += [f'missing: {name}' for name in sorted(wanted - names)]
    for name in sorted(names & wanted):
        path = folder / name
        if path.is_symlink() or not path.stat().st_size:
            out.append(f'{name} is a link or empty')
        elif name in APPS:
            out += app_problems(name, path.read_bytes(), version)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('folder', type=Path)
    parser.add_argument('--version')
    args = parser.parse_args()
    found = problems(args.folder, args.version)
    for problem in found:
        print(f'error: {problem}', file=sys.stderr)
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main())
