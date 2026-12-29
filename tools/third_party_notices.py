"""Third-party license notices for the release bundles, read from the lockfiles.

Covers every external crate that the bundled executables depend on for one
target platform, with the license files each crate ships.

    python3 tools/third_party_notices.py OUT

writes the notices of the 3DS and Wii U apps to OUT: their crates and the
static libraries linked into them. Run it where the apps are built, with the
nightly Rust that builds them: it must see the same lockfiles, and the Wii U
target is a JSON file, which only nightly cargo reads.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess

# The bundled executables' packages, by workspace.
BINARIES = {
    'pc-ver': ('c2-pc', 'c2-launcher', 'c2-vr'),
    '3ds-ver': ('c2-cook',),
}
# The features the release builds turn on, by workspace.
FEATURES = {'pc-ver': ('c2-pc/lua', 'c2-pc/multiplayer')}
# Build dependencies whose sources are compiled into the executables, and
# the file holding the notice of what they compile in: Lua for `mlua` (the
# `lua` feature), whose MIT notice ends its `lua.h`.
COMPILED_IN = {'lua-src': 'lua-5.4.*/lua.h'}
# Crates that ship no license file, and the crate of the same repository and
# author whose license text covers them (nothing else may borrow a text).
SHARES_LICENSE_WITH = {'mlua-sys': 'mlua'}
TARGETS = {'linux': 'x86_64-unknown-linux-gnu', 'windows': 'x86_64-pc-windows-msvc'}
# The console apps: (workspace, package, target, more cargo arguments).
CONSOLES = (
    ('3ds-ver', 'c2-3ds', 'armv6k-nintendo-3ds', ()),
    ('wiiu-ver/perf-probe', 'c2-wiiu-terrain-probe', 'wiiu-ver/perf-probe/powerpc-wiiu.json',
     ('-Z', 'json-target-spec')),
)
LICENSES = 'tools/licenses/'
# The toolchain's libraries linked into the console apps: (name, which app,
# license, source, license files under the repository). The files are the
# upstream projects' own texts.
STATIC_LIBRARIES = (
    ('libctru', '3DS', 'Zlib', 'https://github.com/devkitPro/libctru',
     (LICENSES + 'libctru.txt',)),
    ('citro3d', '3DS', 'Zlib', 'https://github.com/devkitPro/citro3d',
     (LICENSES + 'citro3d.txt',)),
    ('devkitarm-crtls (startup code)', '3DS', 'MPL-2.0',
     'https://github.com/devkitPro/devkitarm-crtls', (LICENSES + 'MPL-2.0.txt',)),
    ('wut', 'Wii U', 'Zlib', 'https://github.com/devkitPro/wut',
     ('wiiu-ver/perf-probe/WUT-LICENSE.txt',)),
    ('newlib and libgloss', '3DS and Wii U', 'see the license files',
     'https://github.com/devkitPro/newlib',
     (LICENSES + 'newlib.txt', LICENSES + 'libgloss.txt')),
    ('Rust standard library', '3DS and Wii U', 'MIT OR Apache-2.0', 'https://www.rust-lang.org/',
     (LICENSES + 'rust-std.txt',)),
    ('libgcc', '3DS and Wii U', 'GPL-3.0-or-later WITH GCC-exception-3.1', 'https://gcc.gnu.org/',
     (LICENSES + 'GCC-exception-3.1.txt', LICENSES + 'GPL-3.0.txt')),
)
LICENSE_FILE = re.compile(r'(?i)^(un)?(licen[cs]e|copying|copyright|notice|ofl|ufl)([-_.].*)?$')
SOURCE_SUFFIXES = ('.rs', '.py', '.c', '.h', '.js', '.json', '.toml', '.png', '.svg')
APACHE_END = 'END OF TERMS AND CONDITIONS'


def cargo_metadata(root, workspace, platform):
    return json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--locked', '--format-version', '1',
         '--filter-platform', TARGETS[platform],
         '--features', ','.join(FEATURES.get(workspace, ())),
         '--manifest-path', str(root / workspace / 'Cargo.toml')]))


def dependencies(metadata, roots):
    """External packages reached from `roots` through normal dependencies."""
    packages = {package['id']: package for package in metadata['packages']}
    nodes = {node['id']: node for node in metadata['resolve']['nodes']}
    queue = [member for member in metadata['workspace_members']
             if packages[member]['name'] in roots]
    if len(queue) != len(roots):
        raise ValueError(f'Bundled package missing from the workspace: {", ".join(roots)}')
    seen = set()
    while queue:
        current = queue.pop()
        if current in seen:
            continue
        seen.add(current)
        queue.extend(dependency['pkg'] for dependency in nodes[current]['deps']
                     if any(kind['kind'] is None for kind in dependency['dep_kinds'])
                     or packages[dependency['pkg']]['name'] in COMPILED_IN)
    # Packages without a source are this repository's own, covered by LICENSE.
    return [packages[identifier] for identifier in seen if packages[identifier]['source']]


def license_texts(package):
    """`(relative name, text)` for each license file the package ships."""
    folder = Path(package['manifest_path']).parent
    files = {path for path in folder.rglob('*')
             if path.is_file() and LICENSE_FILE.match(path.name)
             and path.suffix.lower() not in SOURCE_SUFFIXES}
    if (not files and not package.get('license_file')
            and (package['source'] or '').startswith('git+') and (folder.parent / '.git').exists()):
        # A crate of a git workspace: the license file is at the repository's top.
        folder = folder.parent
        files = {path for path in folder.iterdir()
                 if path.is_file() and LICENSE_FILE.match(path.name)
                 and path.suffix.lower() not in SOURCE_SUFFIXES}
    if package.get('license_file'):
        files.add(folder / package['license_file'])
    texts = []
    for path in sorted(files):
        text = path.read_text(encoding='utf-8', errors='replace')
        text = text.replace('\r\n', '\n').strip()
        if text:
            texts.append((Path(path).relative_to(folder).as_posix(), text))
    if package['name'] in COMPILED_IN:
        for path in sorted(folder.glob(COMPILED_IN[package['name']])):
            text = path.read_text(encoding='utf-8', errors='replace').replace('\r\n', '\n')
            start = text.rfind('* Copyright')
            if start >= 0:
                notice = '\n'.join(line.strip(' *') for line in text[start:].split('\n'))
                texts.append((Path(path).relative_to(folder).as_posix(), notice.strip(' /\n')))
    return texts


def borrowed_from(package, packages, found):
    """`(name, version, texts)` of the crate whose license text covers `package`
    (see SHARES_LICENSE_WITH), if it is among `packages` with the same repository
    and license expression and ships a text."""
    donor = SHARES_LICENSE_WITH.get(package['name'])
    for other in packages:
        key = (other['name'], other['version'])
        if (other['name'] == donor and found[key] and package.get('repository')
                and other.get('repository') == package['repository']
                and other.get('license') == package.get('license')):
            return other['name'], other['version'], found[key]
    return None


INTRO = ('Third-party notices\n\nThe executables in this archive include the following '
         'Rust crates. Each entry\nnames its license and the license texts, '
         'numbered below, that the crate ships.')
CONSOLE_INTRO = ('Third-party notices for the console apps\n\nThe 3DS app (c2-3ds.3dsx, c2-3ds.elf) and '
                 'the Wii U app (c2-wiiu-perf-probe.rpx)\ninclude the following Rust crates, and '
                 'the static libraries listed after them.\nEach entry names its license and the '
                 'license texts, numbered below, that the\ncrate ships.')


def render(packages, intro=INTRO):
    """The notices document; fails if a package's terms cannot be included."""
    packages = sorted({(p['name'], p['version']): p for p in packages}.values(),
                      key=lambda p: (p['name'], p['version']))
    found = {(p['name'], p['version']): license_texts(p) for p in packages}
    # A standard Apache-2.0 text, for crates that offer it but ship no file.
    apache = Counter(text for texts in found.values() for _, text in texts
                     if 'Apache License' in text and APACHE_END in text)
    standard = min(apache, key=lambda text: (-apache[text], text)) if apache else None

    entries, shared, needs_standard = [], {}, False
    for package in packages:
        name, version = package['name'], package['version']
        expression = package.get('license') or 'see the license file'
        lines = [f'{name} {version}', f'License: {expression}']
        if package.get('repository'):
            lines.append(f'Source: {package["repository"]}')
        texts = found[name, version]
        donor = borrowed_from(package, packages, found) if not texts else None
        if donor:
            lines.append(f'No license file in the crate; it is part of the {donor[0]} repository '
                         f'and uses its license text ({donor[0]} {donor[1]}).')
            texts = donor[2]
        if texts:
            for file, text in texts:
                number = shared.setdefault(text, len(shared) + 1)
                lines.append(f'{file}: text {number}')
        elif 'Apache-2.0' in expression and standard:
            needs_standard = True
            lines.append('No license file in the crate; used under Apache-2.0 (appendix).')
        elif expression == 'BSL-1.0':
            lines.append('No license file in the crate; the Boost Software License asks for '
                         'no notice with compiled binaries.')
        else:
            raise ValueError(f'No license text for {name} {version} ({expression})')
        entries.append('\n'.join(lines))

    rule = '=' * 72
    parts = [intro]
    parts.extend(entries)
    if needs_standard:
        parts.append(f'{rule}\nAppendix: Apache License 2.0\n\n{standard}')
    parts.extend(f'{rule}\nText {number}\n\n{text}' for text, number in shared.items())
    return ('\n\n'.join(parts) + '\n').encode()


# Fonts compiled into the executables: (name, license file under the repository).
FONTS = (('Cinzel (classic menu MORE button)',
          'pc-ver/crates/c2-pc/assets/fonts/Cinzel-OFL.txt'),)


def font_notices(root):
    rule = '=' * 72
    return ''.join(f'\n{rule}\nFont: {name}\n\n{(root / path).read_text()}'
                   for name, path in FONTS).encode()


def static_library_notices(root):
    """The static libraries' entries; fails without their license texts."""
    rule = '=' * 72
    parts = []
    for name, apps, expression, source, files in STATIC_LIBRARIES:
        texts = []
        for file in files:
            text = (root / file).read_text(encoding='utf-8').strip()
            if not text:
                raise ValueError(f'Empty license text for {name}: {file}')
            texts.append(text)
        parts.append(f'\n{rule}\nStatic library: {name}\nIn: {apps}\nLicense: {expression}\n'
                     f'Source: {source}\n\n' + '\n\n'.join(texts) + '\n')
    return ''.join(parts).encode()


def collect_consoles(root):
    packages = []
    for workspace, package, target, extra in CONSOLES:
        target = str(root / target) if target.endswith('.json') else target
        metadata = json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--locked', '--format-version', '1', *extra,
             '--filter-platform', target,
             '--manifest-path', str(root / workspace / 'Cargo.toml')]))
        packages.extend(dependencies(metadata, (package,)))
    return render(packages, CONSOLE_INTRO) + static_library_notices(root)


def collect(root, platform):
    packages = []
    for workspace, roots in BINARIES.items():
        packages.extend(dependencies(cargo_metadata(root, workspace, platform), roots))
    return render(packages) + font_notices(root)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument('output', type=Path, help='where to write the console apps\' notices')
    args = parser.parse_args()
    notices = collect_consoles(args.root.resolve())
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(notices)


if __name__ == '__main__':
    main()
