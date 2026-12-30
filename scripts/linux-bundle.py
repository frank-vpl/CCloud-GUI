"""Bundle libmpv and its transitive media libraries for offline Linux use.

Run on the Ubuntu 22.04 CI runner (glibc 2.35): copies the system
libmpv closure into <app>/usr/lib/ccloud so DEB, RPM, AppImage and
tar.gz all ship the same preinstalled media stack and need no
internet for playback components. Only the C/C++ runtime and the
graphics/driver dispatch libraries stay system-provided; those are
declared as package dependencies instead. Every bundled library is
checked to require at most GLIBC_2.35, and the Debian copyright
file of each owning package is copied into the docs.
"""
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys

app = Path(sys.argv[1])
out = app / 'usr/lib/ccloud'
docs = app / 'usr/share/doc/ccloud/third-party'
out.mkdir(parents=True, exist_ok=True)
docs.mkdir(parents=True, exist_ok=True)

LIB_DIRS = [Path('/usr/lib/x86_64-linux-gnu'), Path('/lib/x86_64-linux-gnu'),
            Path('/usr/lib64'), Path('/usr/lib')]
# Runtime and driver-dispatch libraries that must come from the
# target system: glibc/libstdc++ define the ABI floor, and
# GL/EGL/Vulkan/VA-API/VDPAU/DRM loaders talk to installed drivers.
SYSTEM = {
    'libc.so.6', 'libm.so.6', 'libdl.so.2', 'libpthread.so.0',
    'librt.so.1', 'libresolv.so.2', 'libutil.so.1', 'libstdc++.so.6',
    'libgcc_s.so.1', 'ld-linux-x86-64.so.2',
    'libGL.so.1', 'libEGL.so.1', 'libGLX.so.0', 'libGLdispatch.so.0',
    'libOpenGL.so.0', 'libvulkan.so.1', 'libva.so.2', 'libva-drm.so.2',
    'libva-x11.so.2', 'libvdpau.so.1', 'libdrm.so.2',
}


def resolve(name):
    for folder in LIB_DIRS:
        candidate = folder / name
        if candidate.is_file():
            return candidate
        # Some libraries live in a private subdir (e.g.
        # libpulsecommon under pulseaudio/); the app preloads the
        # flat bundle by path, so flattening them is fine.
        for candidate in sorted(folder.glob(f'*/{name}')):
            if candidate.is_file():
                return candidate
    return None


def needed(path):
    info = subprocess.check_output(
        ['readelf', '-d', path], env={**os.environ, 'LC_ALL': 'C'})
    return [s.decode() for s in re.findall(rb'\(NEEDED\).*?\[(.*?)\]', info)]


def glibc_floor(path):
    symbols = subprocess.check_output(['objdump', '-T', path], text=True)
    versions = [int(v) for v in re.findall(r'GLIBC_2\.(\d+)', symbols)]
    return max(versions, default=0)


start = next((n for n in ('libmpv.so.2', 'libmpv.so.1') if resolve(n)), None)
assert start, 'libmpv is not installed on the build runner'
bundled = {}
todo = [start]
while todo:
    name = todo.pop()
    if name in bundled or name in SYSTEM:
        continue
    path = resolve(name)
    assert path, f'cannot resolve bundled dependency {name}'
    bundled[name] = path.resolve()
    todo.extend(needed(path))

for name, path in sorted(bundled.items()):
    floor = glibc_floor(path)
    assert floor <= 35, f'{name} requires GLIBC_2.{floor}, above the 2.35 floor'
    shutil.copyfile(path, out / name)
    # Ship the owning package's copyright/license notice.
    owner = subprocess.run(['dpkg', '-S', str(path)], capture_output=True, text=True)
    if owner.returncode == 0:
        package = owner.stdout.split(':', 1)[0].split(',')[0].strip()
        copyright_file = Path('/usr/share/doc') / package / 'copyright'
        if copyright_file.is_file():
            shutil.copyfile(copyright_file, docs / f'{package}.copyright')

assert (out / start).is_file()
print(f'Bundled {len(bundled)} media libraries into usr/lib/ccloud '
      f'(entry {start}, glibc floor 2.35):')
for name in sorted(bundled):
    print(' ', name)
