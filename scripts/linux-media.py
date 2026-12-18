"""Copy only the transitive ELF dependencies of the upstream media engine."""
from pathlib import Path
import os, re, shutil, subprocess, sys

src, dst = map(Path, sys.argv[1:])
lib = src / 'usr/lib'
out = dst / 'usr/lib'
out.mkdir(parents=True, exist_ok=True)
files = set()
todo = ['libmpv.so.2']
while todo:
    name = todo.pop()
    if name in files or not (lib / name).is_file():
        continue
    assert Path(name).name == name and (lib / name).resolve().is_relative_to(lib.resolve())
    files.add(name)
    info = subprocess.check_output(['readelf', '-d', lib / name], env={**os.environ, 'LC_ALL': 'C'})
    todo.extend(s.decode() for s in re.findall(rb'\(NEEDED\).*?\[(.*?)\]', info))
    target = out / name
    if not target.exists():
        try:
            os.link((lib / name).resolve(), target)
        except OSError:
            shutil.copyfile(lib / name, target)
assert (out / 'libmpv.so.2').is_file()
shutil.copytree(src / 'usr/share/doc', dst / 'usr/share/doc', dirs_exist_ok=True, symlinks=True)
print('Included media libraries:', len(files))
