"""Package optimized Rust builds on their native CI hosts. Python 3.11+."""
from pathlib import Path
import argparse
import hashlib
import os
import platform
import re
import shutil
import subprocess as sp
import sys
import tarfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
TARGET = Path(os.environ.get('CARGO_TARGET_DIR', 'target')).resolve()
OUT = ROOT / 'dist'
WORK = ROOT / 'stage'
UPSTREAM = 'https://github.com/code3-dev/CCloud-GUI/releases/download/v1.0.4/'
VERSION = tomllib.loads(Path('Cargo.toml').read_text())['package']['version']


def run(*args, **kw):
    sp.run([str(x) for x in args], check=True, **kw)


def fetch(url, digest):
    dest = WORK / url.rsplit('/', 1)[1]
    if not dest.exists():
        run('curl.exe' if os.name == 'nt' else 'curl', '--fail', '--location',
            '--retry', '3', '--output', dest, url)
    with dest.open('rb') as f:
        if hashlib.file_digest(f, 'sha256').hexdigest() != digest:
            raise RuntimeError(f'SHA256 mismatch for {dest}. Check the upstream release.')
    return dest


WINDOWS_PAYLOAD = (
    'CCloud.exe', 'libmpv-2.dll', 'vulkan-1.dll', 'LICENSE.txt',
    'Vazirmatn-OFL.txt', 'GPL-2.txt', 'LGPL-2.1.txt', 'THIRD-PARTY.txt',
)
PORTABLE = OUT / 'CCloud-windows-portable.zip'


def windows_portable():
    folder = WORK / 'windows'
    folder.mkdir(exist_ok=True)
    mpv = fetch('https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/'
                '20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z',
                '9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5')
    run('7z', 'e', '-r', '-y', f'-o{folder}', mpv, 'libmpv-2.dll')
    assert (folder / 'libmpv-2.dll').stat().st_size > 1000000
    base = fetch(UPSTREAM + 'CCloud-windows-portable.zip',
                 'd6a82e36220cbbf532143881d260e733960cdbea34cc373902e3885eed58bff5')
    with zipfile.ZipFile(base) as archive:
        name = next(k for k in archive.namelist() if k.lower().endswith('vulkan-1.dll'))
        (folder / 'vulkan-1.dll').write_bytes(archive.read(name))
    shutil.copy2(TARGET / 'release/ccloud.exe', folder / 'CCloud.exe')
    shutil.copy2('LICENSE', folder / 'LICENSE.txt')
    shutil.copy2('assets/OFL-Vazirmatn.txt', folder / 'Vazirmatn-OFL.txt')
    for file in ('GPL-2.txt', 'LGPL-2.1.txt', 'THIRD-PARTY.txt'):
        shutil.copy2(Path('packaging') / file, folder)
    # Always finish the portable build independently of the installer.
    with zipfile.ZipFile(PORTABLE, 'w', zipfile.ZIP_DEFLATED) as z:
        for name in WINDOWS_PAYLOAD:
            z.write(folder / name, name)
        z.writestr('portable.flag', b'')


def windows_installer():
    # The Linux CI runner and local Windows builders use identical staged
    # files. Resolve paths from the script directory, regardless of the caller.
    folder = WORK / 'windows'
    folder.mkdir(exist_ok=True)
    with zipfile.ZipFile(PORTABLE) as z:
        for name in WINDOWS_PAYLOAD:
            if z.namelist().count(name) != 1 or not z.getinfo(name).file_size:
                raise RuntimeError(f'Missing or duplicate Windows payload: {name}')
            with z.open(name) as src, (folder / name).open('wb') as dest:
                shutil.copyfileobj(src, dest)
    nsis = shutil.which('makensis')
    if not nsis and os.name == 'nt':
        nsis = str(Path(os.environ.get('ProgramFiles(x86)', r'C:\Program Files (x86)')) / 'NSIS/makensis.exe')
    if not nsis or not Path(nsis).is_file():
        raise RuntimeError('Install NSIS 3 and add makensis to PATH.')
    output = OUT / 'CCloud-windows-setup.exe'
    output.unlink(missing_ok=True)
    args = [nsis, '/V4' if os.name == 'nt' else '-V4', 'windows.nsi']
    # Preserve the compiler error itself, including the failing NSIS line.
    proc = sp.run(args, cwd=ROOT / 'packaging', stdout=sp.PIPE, stderr=sp.STDOUT)
    log = proc.stdout.decode('utf-8', errors='replace')
    print(log, flush=True)
    if proc.returncode or not output.is_file():
        raise SystemExit(f'NSIS packaging failed ({proc.returncode})\n{log[-1800:]}')
    run('7z', 't', output)


def windows():
    windows_portable()
    windows_installer()


def linux():
    app = WORK / 'linux'
    usr = app / 'usr'
    docs = usr / 'share/doc/ccloud'
    icons = usr / 'share/icons/hicolor/256x256/apps'
    desktop = usr / 'share/applications'
    for folder in (usr / 'bin', docs, icons, desktop):
        folder.mkdir(parents=True)
    binary = usr / 'bin/ccloud'
    shutil.copy2(TARGET / 'release/ccloud', binary)
    shutil.copy2('packaging/ccloud.desktop', desktop)
    run('convert', 'assets/logo.png', '-resize', '256x256', icons / 'ccloud.png')
    for path in ('LICENSE', 'assets/OFL-Vazirmatn.txt', 'packaging/THIRD-PARTY.txt'):
        shutil.copy2(path, docs)
    nfpm = fetch('https://github.com/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_Linux_x86_64.tar.gz',
                 '494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15')
    with tarfile.open(nfpm) as tg:
        tool = WORK / 'nfpm'
        tool.write_bytes(tg.extractfile(next(p for p in tg if Path(p.name).name == 'nfpm' and p.isfile())).read())
        tool.chmod(0o755)
    # Bundle libmpv + transitive media libraries (glibc 2.35 floor
    # on this runner) before packaging so DEB/RPM/AppImage/tar all
    # carry the same offline media stack.
    run(sys.executable, 'scripts/linux-bundle.py', app)
    for name in ('GPL-2', 'GPL-3', 'LGPL-2.1', 'LGPL-3'):
        shutil.copy2(Path('/usr/share/common-licenses') / name, docs)
    symbols = sp.check_output(['objdump', '-T', binary], text=True)
    minimum = max([35] + [int(v) for v in re.findall(r'GLIBC_2\.(\d+)', symbols)])
    config = WORK / 'nfpm.yaml'
    config.write_text(Path('packaging/nfpm.yaml').read_text().replace('2.35)', f'2.{minimum})')
                      .replace('glibc >= 2.35', f'glibc >= 2.{minimum}'))
    linux_x64 = OUT / 'CCloud-linux-x86_64'
    for package in ('deb', 'rpm'):
        run(tool, 'package', '--config', config, '--packager', package,
            '--target', linux_x64.with_suffix(f'.{package}'))
    base = fetch(UPSTREAM + 'CCloud-1.0.4%2B5-linux.AppImage',
                 'dbc8a1e83cc4afb5e89f947f1604f8fd19e0ae1de747a9e55c418e55fe895d0e')
    # The pinned release contains a 944632-byte type-2 runtime followed by SquashFS.
    with base.open('rb') as f:
        runtime = f.read(944632)
        assert f.read(4) == b'hsqs'
    shutil.copy2('packaging/AppRun', app)
    (app / 'AppRun').chmod(0o755)
    shutil.copy2(icons / 'ccloud.png', app)
    shutil.copy2('packaging/ccloud.desktop', app)
    (app / '.DirIcon').symlink_to('ccloud.png')
    (app / 'README.txt').write_text(f'CCloud {VERSION} by Hossein Pira. Run ./AppRun. Requires glibc 2.{minimum}+. '
        'libmpv and its media libraries are bundled in usr/lib/ccloud for offline playback; '
        'only the system C/C++ runtime and graphics/driver libraries are used. See usr/share/doc.')
    with tarfile.open(OUT / 'CCloud-linux.tar.gz', 'w:gz', compresslevel=5) as tg:
        tg.add(app, arcname='CCloud')
    squash = WORK / 'app.squashfs'
    run('mksquashfs', app, squash, '-all-root', '-noappend', '-comp', 'zstd',
        '-Xcompression-level', '14', '-b', '1M', '-processors', '3', '-no-progress')
    image = linux_x64.with_suffix('.AppImage')
    with image.open('wb') as dst, squash.open('rb') as src:
        dst.write(runtime)
        shutil.copyfileobj(src, dst)
    image.chmod(0o755)
    run(image, '--appimage-extract', 'usr/bin/ccloud', cwd=WORK)
    run('cmp', binary, WORK / 'squashfs-root/usr/bin/ccloud')


def macos():
    base = fetch(UPSTREAM + 'CCloud-macos-universal.zip',
                 '8a92c36ea0cd037297890f5e425728eb388aebe38c11282f05d92cb2c5b9ec0f')
    universal = WORK / 'CCloud'
    run('lipo', '-create', TARGET / 'x86_64-apple-darwin/release/ccloud',
        TARGET / 'aarch64-apple-darwin/release/ccloud', '-output', universal)
    run('lipo', universal, '-verify_arch', 'arm64', 'x86_64')
    folder = WORK / 'mac'
    app = folder / 'CCloud.app'
    run(sys.executable, 'scripts/mac-bundle.py', universal, base, app)
    for framework in sorted((app / 'Contents/Frameworks').glob('*.framework')):
        run('codesign', '--force', '--sign', '-', framework)
    run('codesign', '--force', '--sign', '-', app)
    run('codesign', '--verify', '--deep', '--strict', app)
    (folder / 'Applications').symlink_to('/Applications')
    dmg = OUT / 'CCloud-macos-universal.dmg'
    run('hdiutil', 'create', '-volname', 'CCloud', '-srcfolder', folder,
        '-format', 'UDZO', '-ov', dmg)
    run('hdiutil', 'verify', dmg)
    (folder / 'CCloud.portable').write_text('Keep this marker beside CCloud.app to use CCloud-Data.')
    run('zip', '-qyr', OUT / 'CCloud-macos-universal.zip', 'CCloud.app', 'CCloud.portable', cwd=folder)


if __name__ == '__main__':
    OUT.mkdir(exist_ok=True)
    WORK.mkdir(exist_ok=True)
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--windows-stage', choices=['portable', 'installer'])
    stage = cli.parse_args().windows_stage
    if stage == 'installer':
        windows_installer()
    elif stage == 'portable':
        windows_portable()
    else:
        {'Windows': windows, 'Darwin': macos, 'Linux': linux}[platform.system()]()
