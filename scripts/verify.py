"""Quick structural checks for every artifact downloaded by the assemble job."""
from pathlib import Path
import struct
import sys
import tarfile
import zipfile

root = Path(sys.argv[1])
expected = {
    'CCloud-windows-setup.exe': b'MZ',
    'CCloud-windows-portable.zip': b'PK',
    'CCloud-linux-x86_64.AppImage': b'\x7fELF',
    'CCloud-linux.tar.gz': b'\x1f\x8b',
    'CCloud-linux-x86_64.deb': b'!<arch>\n',
    'CCloud-linux-x86_64.rpm': b'\xed\xab\xee\xdb',
    'CCloud-macos-universal.dmg': None,
    'CCloud-macos-universal.zip': b'PK',
}
for name, magic in expected.items():
    path = root / name
    assert path.stat().st_size > 1_000_000, name
    with path.open('rb') as f:
        if magic:
            assert f.read(len(magic)) == magic, name
        else:
            f.seek(-512, 2)
            assert f.read(4) == b'koly', name
        if name.endswith('.AppImage'):
            f.seek(8)
            assert f.read(3) == b'AI\x02'
    print('OK', path.name)
with zipfile.ZipFile(root / 'CCloud-windows-portable.zip') as archive:
    assert archive.testzip() is None
    assert {'CCloud.exe', 'libmpv-2.dll', 'vulkan-1.dll', 'portable.flag'} <= set(archive.namelist())
    for name in ('CCloud.exe', 'libmpv-2.dll'):
        with archive.open(name) as f:
            assert f.read(2) == b'MZ'
            f.seek(0x3c)
            offset, = struct.unpack('<I', f.read(4))
            f.seek(offset)
            assert f.read(6) == b'PE\x00\x00\x64\x86'
with zipfile.ZipFile(root / 'CCloud-macos-universal.zip') as archive:
    assert archive.testzip() is None
    assert 'CCloud.portable' in archive.namelist()
    for path in ('MacOS/CCloud', 'Frameworks/Mpv.framework/Versions/A/Mpv'):
        b = archive.read('CCloud.app/Contents/' + path)
        magic, count = struct.unpack_from('>II', b)
        assert magic == 0xcafebabe and count == 2, path
        assert {struct.unpack_from('>I', b, 8 + n * 20)[0] for n in range(2)} == {0x1000007, 0x100000c}
with tarfile.open(root / 'CCloud-linux.tar.gz') as tg:
    assert tg.getmember('CCloud/AppRun').mode & 0o111
    assert tg.getmember('CCloud/usr/bin/ccloud').mode & 0o111
    names = tg.getnames()
    bundled = [n for n in names if n.startswith('CCloud/usr/lib/ccloud/libmpv.so.')]
    assert bundled and tg.getmember(bundled[0]).size > 100000, names
    assert sum(n.startswith('CCloud/usr/lib/ccloud/') for n in names) > 10, names
# DEB carries the same offline bundle and no libmpv dependency.
import io
deb = (root / 'CCloud-linux-x86_64.deb').read_bytes()
assert b'libmpv2' not in deb and b'libmpv1' not in deb
offset = 8
payload = None
while offset < len(deb):
    header = deb[offset:offset + 60]
    name = header[:16].decode().strip()
    size = int(header[48:58].decode().strip())
    body = deb[offset + 60:offset + 60 + size]
    if name.startswith('data.tar'):
        payload = body
    offset += 60 + size + (size % 2)
assert payload, 'deb data.tar missing'
with tarfile.open(fileobj=io.BytesIO(payload)) as tg:
    names = tg.getnames()
    assert any('usr/lib/ccloud/libmpv.so.' in n for n in names), names
    assert sum('usr/lib/ccloud/' in n for n in names) > 10, names
# RPM header dependency strings are uncompressed; payload file list too.
rpm = (root / 'CCloud-linux-x86_64.rpm').read_bytes()
assert b'libmpv.so.2()(64bit)' not in rpm
assert b'/usr/lib/ccloud' in rpm or b'lib/ccloud' in rpm
print('Offline Linux bundle verified in tar.gz, DEB and RPM')
