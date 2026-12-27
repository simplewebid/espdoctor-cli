"""Require review for any new or changed dependency license; do not license the host."""
import json, subprocess
expected={'nix':'MIT','cfg-if':'MIT OR Apache-2.0','libc':'MIT OR Apache-2.0','bitflags':'MIT/Apache-2.0'}
meta=json.loads(subprocess.check_output(['cargo','metadata','--locked','--format-version','1']))
actual={p['name']:p['license'] for p in meta['packages'] if p['source'] is not None}
if actual!=expected:raise SystemExit('Dependency license declarations changed; review before release')
print('Reviewed declarations:',actual)
