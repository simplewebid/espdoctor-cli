#!/usr/bin/env bash
# Run after validation. Explicit allowlist; no repository snapshot or firmware.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
name=espdoctor-0.9.0-beta.2-linux-x86_64
[[ $(uname -sm) == 'Linux x86_64' && $(target/release/espdoctor --version) == 'espdoctor 0.9.0-beta.2' ]]
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
p=$tmp/$name; mkdir -p "$p"/{bin,assets,completions,docs,notices} dist
install -m755 target/release/espdoctor "$p/bin/"
cp assets/{logo.svg,banner.svg,terminal-preview.png} "$p/assets/"
cp LICENSE CONTRIBUTING.md CODE_OF_CONDUCT.md SUPPORT.md SECURITY.md README.md QUICKSTART.md CHANGELOG.md THIRD-PARTY-NOTICES.md "$p/"
cp completions/{_espdoctor,espdoctor.bash,espdoctor.fish} "$p/completions/"
cp docs/{compatibility,installation,cli-reference,benchmark,release-0.9.0,release-0.9.0-beta.2,signal-analysis,protocol-decoding,recording-formats,embedded-debugging,firmware-formats,external-probe,hardware-validation,active-diagnostics,protocol-v1}.md "$p/docs/"
python3 - "$p/notices" <<'PY'
from pathlib import Path
import json,shutil,sys,subprocess
out=Path(sys.argv[1]);meta=json.loads(subprocess.check_output(['cargo','metadata','--locked','--offline','--format-version','1']))
allowed={'nix','cfg-if','libc','bitflags'}
for pkg in meta['packages']:
 if pkg['source'] is None or pkg['name'] not in allowed:continue
 licenses=list(Path(pkg['manifest_path']).parent.glob('LICENSE*'))
 for f in licenses:shutil.copyfile(f,out/(pkg['name']+'-'+pkg['version']+'-'+f.name))
rust=Path(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())/'share/doc/rust';shutil.copyfile(rust/'COPYRIGHT-library.html',out/'Rust-standard-library.html')
PY
python3 - "$p" <<'PY'
from pathlib import Path
import hashlib, json, os, platform, subprocess, sys
p = Path(sys.argv[1])
def output(*args):
    return subprocess.check_output(args, text=True).strip()
def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()
metadata = {
    'schema_version': 1,
    'release_version': '0.9.0-beta.2',
    'source_commit': output('git', 'rev-parse', 'HEAD'),
    'source_commit_exact': subprocess.run(['git', 'diff-index', '--quiet', 'HEAD', '--']).returncode == 0,
    'rustc': output('rustc', '--version'),
    'cargo': output('cargo', '--version'),
    'rustc_host': output('rustc', '-vV'),
    'target_triple': 'x86_64-unknown-linux-gnu',
    'build_profile': 'release',
    'locked_dependencies': True,
    'cargo_lock_sha256': sha256(Path('Cargo.lock')),
    'binary_sha256': sha256(Path('target/release/espdoctor')),
    'platform': platform.platform(),
}
(p / 'BUILD-PROVENANCE.json').write_text(json.dumps(metadata, indent=2) + '\n')
metadata_cmd = ['cargo', 'metadata', '--locked', '--offline', '--format-version', '1']
cargo_metadata = json.loads(subprocess.check_output(metadata_cmd, text=True))
packages = []
for pkg in cargo_metadata['packages']:
    if pkg['source'] is not None:
        packages.append({'name': pkg['name'], 'version': pkg['version'], 'source': pkg['source'], 'license': pkg.get('license')})
(p / 'DEPENDENCY-INVENTORY.json').write_text(json.dumps({'schema_version': 1, 'packages': sorted(packages, key=lambda x: (x['name'], x['version']))}, indent=2) + '\n')
PY
(cd "$p" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > "$tmp/sums" && cp "$tmp/sums" SHA256SUMS)
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -C "$tmp" -czf "$root/dist/$name.tar.gz" "$name"
python3 tools/verify-archive.py "dist/$name.tar.gz"
cp docs/release-0.9.0-beta.2.md dist/RELEASE_NOTES.md
(cd dist && sha256sum "$name.tar.gz" > SHA256SUMS && sha256sum -c SHA256SUMS)
mkdir "$tmp/check"; tar -C "$tmp/check" -xzf "dist/$name.tar.gz"; (cd "$tmp/check/$name" && sha256sum -c SHA256SUMS >/dev/null); python3 tools/release-smoke.py "$tmp/check/$name/bin/espdoctor"
