#!/usr/bin/env bash
# Run after validation. Explicit allowlist; no repository snapshot or firmware.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
name=espdoctor-0.9.0-beta.1-linux-x86_64
[[ $(uname -sm) == 'Linux x86_64' && $(target/release/espdoctor --version) == 'espdoctor 0.9.0-beta.1' ]]
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
p=$tmp/$name; mkdir -p "$p"/{bin,assets,completions,docs,notices} dist
install -m755 target/release/espdoctor "$p/bin/"
cp assets/{logo.svg,banner.svg,terminal-preview.png} "$p/assets/"
cp CONTRIBUTING.md CODE_OF_CONDUCT.md SUPPORT.md SECURITY.md README.md QUICKSTART.md CHANGELOG.md THIRD-PARTY-NOTICES.md "$p/"
cp completions/{_espdoctor,espdoctor.bash,espdoctor.fish} "$p/completions/"
cp docs/{compatibility,installation,cli-reference,benchmark,release-0.9.0,release-0.9.0-beta.1,signal-analysis,protocol-decoding,recording-formats,embedded-debugging,firmware-formats,external-probe,hardware-validation,active-diagnostics,protocol-v1}.md "$p/docs/"
python3 - "$p/notices" <<'PY'
from pathlib import Path
import json,shutil,sys,subprocess
out=Path(sys.argv[1]);meta=json.loads(subprocess.check_output(['cargo','metadata','--locked','--offline','--format-version','1']))
for pkg in meta['packages']:
 if pkg['source'] is None:continue
 licenses=list(Path(pkg['manifest_path']).parent.glob('LICENSE*'));assert licenses
 for f in licenses:shutil.copyfile(f,out/(pkg['name']+'-'+pkg['version']+'-'+f.name))
rust=Path(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())/'share/doc/rust';shutil.copyfile(rust/'COPYRIGHT-library.html',out/'Rust-standard-library.html')
PY
(cd "$p" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > "$tmp/sums" && cp "$tmp/sums" SHA256SUMS)
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -C "$tmp" -czf "$root/dist/$name.tar.gz" "$name"
python3 tools/verify-archive.py "dist/$name.tar.gz"
cp docs/release-0.9.0-beta.1.md dist/RELEASE_NOTES.md
(cd dist && sha256sum "$name.tar.gz" > SHA256SUMS && sha256sum -c SHA256SUMS)
mkdir "$tmp/check"; tar -C "$tmp/check" -xzf "dist/$name.tar.gz"; (cd "$tmp/check/$name" && sha256sum -c SHA256SUMS >/dev/null); python3 tools/release-smoke.py "$tmp/check/$name/bin/espdoctor"
