"""Offline host binary contract. Usage: python3 tools/release-smoke.py /absolute/path/to/espdoctor"""
import fcntl, json, os, pty, select, signal, struct, subprocess, sys, tempfile, termios, time
from pathlib import Path
exe=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    env=dict(os.environ,HOME=tmp,XDG_CONFIG_HOME=tmp+'/config',XDG_DATA_HOME=tmp+'/data',NO_COLOR='1',TERM='xterm')
    def cli(*args,code=0):
        p=subprocess.run([exe,*args],cwd=tmp,env=env,capture_output=True,timeout=12);assert p.returncode==code,(args,p.stderr);assert b'\x1b' not in p.stdout;return p.stdout.decode()
    assert cli('--version').strip()=='espdoctor 0.9.0-beta.1';assert 'doctor' in cli('--help');cli();cli('detect');assert 'SSD1306' in cli('component','ssd1306');cli('boards');cli('firmware','list');cli('doctor','--verbose');j=json.loads(cli('doctor','--json'));assert j['schema_version']==1 and all(c['status'] in ['READY','MISSING','INCOMPATIBLE','OPTIONAL','NOT TESTED'] for c in j['checks']);assert not Path(tmp,'config').exists() and not Path(tmp,'data').exists()
    for mode,cases in [('run','healthy i2c-missing sensor-mismatch low-memory unsupported-command noisy-serial disconnection timeout'),('crash','null-pointer watchdog stack-overflow brownout'),('signal','pwm irregular-pwm constant uart uart-framing-error i2c i2c-nack spi spi-incomplete voltage-drop')]:
        for case in cases.split():
            path=Path(tmp,case+'.json');out=cli('simulate',mode,'--scenario',case,'--report',path,code=int(case in ['unsupported-command','disconnection','timeout']));assert 'NOT A PHYSICAL' in out,case
            if case in ['unsupported-command','timeout','disconnection']:assert not path.exists()
            else:assert 'NOT A PHYSICAL' in str(json.loads(path.read_text())),case
    for width,interrupt in [(32,False),(90,True)]:
        m,s=pty.openpty();fcntl.ioctl(s,termios.TIOCSWINSZ,struct.pack('HHHH',40,width,0,0));p=subprocess.Popen([exe],stdin=s,stdout=s,stderr=s,cwd=tmp,env=env);os.close(s)
        def prompt():
            data=b'';deadline=time.monotonic()+4
            while b'espdoctor >' not in data:
                if not select.select([m],[],[],max(0,deadline-time.monotonic()))[0]:raise RuntimeError('menu timeout')
                data+=os.read(m,8192)
            return data.decode()
        try:
            text=prompt();assert ('████' in text)==(width==90) and '\x1b' not in text and 'Selected endpoint: none' in text
            if interrupt:p.send_signal(signal.SIGINT)
            else:os.write(m,b'bad\n');assert 'listed number' in prompt();os.write(m,b'29\n');assert 'SYSTEM READINESS' in prompt();os.write(m,b'0\n')
            assert p.wait(timeout=4)==(130 if interrupt else 0)
        finally:
            if p.poll() is None:p.kill();p.wait()
            os.close(m)
print('Install/relocation, doctor JSON, 22 scenarios and narrow/wide private PTYs: OK')
