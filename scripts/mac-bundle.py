"""Build a new universal CCloud bundle using the upstream media frameworks."""
from pathlib import Path
import plistlib
import re
import shutil
import sys
import tomllib
from zipfile import ZipFile

binary, archive, app = map(Path, sys.argv[1:])
root = app / 'Contents'
resources = root / 'Resources'
resources.mkdir(parents=True)
(root / 'MacOS').mkdir()
shutil.copy2(binary, root / 'MacOS/CCloud')
(root / 'MacOS/CCloud').chmod(0o755)
release = tomllib.loads(Path('Cargo.toml').read_text())['package']['version']
info = dict(CFBundleName='CCloud', CFBundleDisplayName='CCloud',
            CFBundleExecutable='CCloud', CFBundleIdentifier='dev.code3.ccloud',
            CFBundleIconFile='AppIcon.icns', CFBundlePackageType='APPL',
            CFBundleInfoDictionaryVersion='6.0', CFBundleVersion=release,
            CFBundleShortVersionString=release, LSMinimumSystemVersion='11.0',
            NSHighResolutionCapable=True, NSHumanReadableCopyright='CCloud by Hossein Pira',
            NSPrincipalClass='NSApplication')
(root / 'Info.plist').write_bytes(plistlib.dumps(info))
for src in ['assets/OFL-Vazirmatn.txt', 'LICENSE', 'packaging/THIRD-PARTY.txt',
            'packaging/GPL-2.txt', 'packaging/LGPL-2.1.txt']:
    shutil.copy2(src, resources)
with ZipFile(archive) as z:
    prefix = next(n.split('Frameworks/Mpv.framework/')[0] for n in z.namelist()
                  if 'Frameworks/Mpv.framework/' in n)
    (resources / 'AppIcon.icns').write_bytes(z.read(prefix + 'Resources/AppIcon.icns'))
    pending = {'Mpv'}
    included = set()
    while pending:
        name = pending.pop()
        if name in included:
            continue
        included.add(name)
        framework = f'Frameworks/{name}.framework'
        base = root / framework
        version = base / 'Versions/A'
        version.mkdir(parents=True)
        path = f'{prefix}{framework}/Versions/A/'
        blob = z.read(path + name)
        assert blob[:4] == bytes.fromhex('cafebabe'), name
        pending.update(v.decode() for v in re.findall(rb'@rpath/([a-zA-Z0-9_+-]+)\.framework/', blob))
        (version / name).write_bytes(blob)
        (version / name).chmod(0o755)
        (version / 'Resources').mkdir()
        (version / 'Resources/Info.plist').write_bytes(z.read(path + 'Resources/Info.plist'))
        (base / 'Versions/Current').symlink_to('A')
        (base / name).symlink_to('Versions/Current/' + name)
        (base / 'Resources').symlink_to('Versions/Current/Resources')
    print('Media frameworks:', sorted(included))
