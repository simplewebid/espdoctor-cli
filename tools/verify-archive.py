"""Validate exact beta archive layout, regular files, sizes, checksums and private path exclusion before extraction."""
import hashlib, tarfile, sys
from pathlib import PurePosixPath, Path
NAME='espdoctor-0.9.0-beta.2-linux-x86_64'
ROOT='LICENSE README.md QUICKSTART.md CHANGELOG.md THIRD-PARTY-NOTICES.md SUPPORT.md CONTRIBUTING.md SECURITY.md CODE_OF_CONDUCT.md BUILD-PROVENANCE.json DEPENDENCY-INVENTORY.json SHA256SUMS'.split()
FILES=set(ROOT+['bin/espdoctor']+['assets/'+n for n in ['banner.svg','logo.svg','terminal-preview.png']]+['completions/'+n for n in ['_espdoctor','espdoctor.bash','espdoctor.fish']]+['docs/'+n+'.md' for n in 'installation cli-reference benchmark release-0.9.0 release-0.9.0-beta.2 signal-analysis protocol-decoding recording-formats embedded-debugging firmware-formats external-probe hardware-validation active-diagnostics protocol-v1 compatibility'.split()]+['notices/Rust-standard-library.html','notices/nix-0.26.4-LICENSE']+['notices/'+p+'-LICENSE-'+s for p in ['libc-0.2.191','bitflags-1.3.2','cfg-if-1.0.5'] for s in ['MIT','APACHE']]+['notices/bitflags-2.13.2-LICENSE-MIT','notices/bitflags-2.13.2-LICENSE-APACHE'])
def verify(path):
    seen=set();hashes={};manifest=b'';size=0
    with tarfile.open(path,'r:gz') as tf:
        for m in tf:
            parts=PurePosixPath(m.name).parts
            if not parts or parts[0]!=NAME or '..' in parts or m.name in seen:raise ValueError('unexpected or repeated path')
            seen.add(m.name);n='/'.join(parts[1:])
            if m.isdir() and (not n or any(f.startswith(n+'/') for f in FILES)):continue
            size+=m.size
            if not m.isfile() or n not in FILES or size>16*1024*1024 or m.mode & 0o7000:raise ValueError('unexpected file/type/size/mode')
            b=tf.extractfile(m).read()
            if n=='SHA256SUMS':manifest=b
            else:hashes[n]=hashlib.sha256(b).hexdigest()
            if n=='bin/espdoctor' and (not b.startswith(b'\x7fELF') or bytes(Path.home())+b'/' in b):raise ValueError('not a release ELF or contains build-home path')
    expected=''.join(f'{hashes[n]}  ./{n}\n' for n in sorted(hashes)).encode()
    if set(hashes)!=FILES-{'SHA256SUMS'} or expected!=manifest:raise ValueError('missing member or digest mismatch')
if __name__=='__main__':verify(sys.argv[1]);print('Verified exact member allowlist and internal SHA-256 manifest')
