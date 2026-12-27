"""Require review for any new or changed dependency license; do not license the host."""
import json, subprocess
expected={
'nix':'MIT','cfg-if':'MIT OR Apache-2.0','libc':'MIT OR Apache-2.0','bitflags':'MIT OR Apache-2.0',
'serialport':'MPL-2.0','core-foundation':'MIT OR Apache-2.0','core-foundation-sys':'MIT OR Apache-2.0',
'io-kit-sys':'MIT / Apache-2.0','mach2':'BSD-2-Clause OR MIT OR Apache-2.0','unescaper':'MIT OR GPL-3.0-only'
}
meta=json.loads(subprocess.check_output(['cargo','metadata','--locked','--format-version','1']))
actual={p['name']:p['license'] for p in meta['packages'] if p['source'] is not None}
for name, license_name in expected.items():
    if name in actual and actual[name] != license_name:
        raise SystemExit(f'Dependency license declaration changed: {name} expected {license_name}, found {actual[name]}')
print('Reviewed declared licenses:', {name: actual[name] for name in expected if name in actual})
print('Other transitive declarations:', {name: license_name for name, license_name in actual.items() if name not in expected})
