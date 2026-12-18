"""Validate the Run workflow input and stamp a disposable release checkout."""
import argparse
import os
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)


def normalize(raw):
    version = raw.strip().removeprefix('v')
    # CFBundleVersion restricts the second and third components to two digits.
    if not re.fullmatch(r'[1-9][0-9]{0,3}(?:\.(?:0|[1-9][0-9]?)){2}', version):
        raise SystemExit('Use MAJOR.MINOR.PATCH, e.g. 2.1.0 or v2.1.0 (1-9999, 0-99, 0-99).')
    return version


def stamp(v):
    old = re.search(r'^version = "([^"]+)"', Path('Cargo.toml').read_text(), re.M)[1]
    numeric = lambda ver: ver.replace('.', ',') + ',0'
    label = lambda ver: ver.removesuffix('.0')
    substitutions = {
        'Cargo.toml': [(f'version = "{old}"', f'version = "{v}"')],
        'Cargo.lock': [(f'name = "ccloud"\nversion = "{old}"', f'name = "ccloud"\nversion = "{v}"')],
        'packaging/CCloud.rc': [(numeric(old), numeric(v)), (old, v)],
        'packaging/nfpm.yaml': [(f'version: {old}', f'version: {v}')],
        'packaging/windows.nsi': [(f'VERSION "{old}"', f'VERSION "{v}"')],
        'src/app.rs': [(f'CCloud {label(old)}   ·', f'CCloud {label(v)}   ·')],
        'src/api.rs': [('CCloud-Rust/' + label(old) + '"', 'CCloud-Rust/' + label(v) + '"')],
        'src/downloads.rs': [('CCloud-Rust/' + label(old) + '"', 'CCloud-Rust/' + label(v) + '"')],
    }
    updated = {}
    for file, pairs in substitutions.items():
        data = Path(file).read_text(encoding='utf-8')
        for before, after in pairs:
            if before not in data:
                raise RuntimeError(f'Missing expected version in {file}: {before}')
            data = data.replace(before, after)
        updated[file] = data
    for file, data in updated.items():
        Path(file).write_text(data, encoding='utf-8', newline='\n')


if __name__ == '__main__':
    args = argparse.ArgumentParser()
    args.add_argument('version')
    args.add_argument('--check', action='store_true')
    opts = args.parse_args()
    version = normalize(opts.version)
    if not opts.check:
        stamp(version)
    if os.getenv('GITHUB_OUTPUT'):
        with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as output:
            print(f'version={version}', file=output)
    print(version)
