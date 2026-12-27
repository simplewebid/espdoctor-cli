"""Negative release tests: disallow an unexpected member, link or modified manifest."""
import io, pathlib, runpy, sys, tarfile, tempfile
m=runpy.run_path(str(pathlib.Path(__file__).with_name('verify-archive.py')))
with tempfile.TemporaryDirectory() as d:
 for case in ('extra','link','tampered'):
    path=pathlib.Path(d)/'bad.tar.gz'
    with tarfile.open(sys.argv[1]) as src,tarfile.open(path,'w:gz') as dst:
        for member in src:
            data=src.extractfile(member).read() if member.isfile() else None
            if case=='tampered' and member.name.endswith('/README.md'):data=bytes([data[0]^1])+data[1:]
            dst.addfile(member,io.BytesIO(data) if data is not None else None)
        if case!='tampered':
            item=tarfile.TarInfo(m['NAME']+'/unexpected');item.type=tarfile.SYMTYPE if case=='link' else tarfile.REGTYPE;item.linkname='../../outside' if case=='link' else '';dst.addfile(item)
    try:m['verify'](path)
    except ValueError:continue
    raise SystemExit('Verifier accepted '+case)
print('Rejected extra file, symlink and modified contents')
