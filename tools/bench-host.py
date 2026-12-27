"""Linux warm-cache host CLI benchmark. Run from checkout: python3 tools/bench-host.py BINARY."""
import json, os, pty, statistics, sys, tempfile, time, subprocess, fcntl, termios, struct
from pathlib import Path
exe = str(Path(sys.argv[1]).resolve())
root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    d = Path(tmp); env = dict(os.environ, HOME=tmp, XDG_CONFIG_HOME=tmp, NO_COLOR='1', LC_ALL='C')
    log=d/'saved.log'; log.write_bytes((root/'tests/fixtures/esp32s3-no-oled.log').read_bytes()*200)
    sig=d/'signal.csv'; sig.write_text('time_us,D0\n'+''.join(f'{i},{int(i%10<3)}\n' for i in range(65536)))
    helper=str(d/'rss'); subprocess.run(['cc',str(root/'tools/bench-rss.c'),'-o',helper],check=True)
    fw=root/'target/firmware/s3-n8'; out={}
    for name,args in [('startup',['--version']),('menu',[]),('log',['analyze-log',str(log)]),('signal',['signal','analyze',str(sig),'--channel','D0']),('elf',['elf-info',str(fw/'firmware.elf')]),('firmware',['firmware','inspect',str(fw/'firmware.bin')]),('virtual',['simulate','run','--scenario','healthy'])]:
        times=[];rss=[]
        for i in range(8):
            if name=='menu':
                master,fd=pty.openpty();fcntl.ioctl(fd,termios.TIOCSWINSZ,struct.pack('HHHH',40,90,0,0));os.write(master,b'0\n')
            else: fd=os.open(os.devnull,os.O_RDWR)
            start=time.perf_counter_ns();pid=os.posix_spawn(exe,[exe,*args],env,file_actions=[(os.POSIX_SPAWN_DUP2,fd,n) for n in (0,1,2)]);_,status,usage=os.wait4(pid,0);end=time.perf_counter_ns();os.close(fd)
            if name=='menu': os.close(master)
            if status: raise SystemExit((name,status))
            if i: times.append((end-start)/1e6);rss.append(usage.ru_maxrss)
        # Separate memory pass; the launcher is not timed.
        rss=[]
        for _ in range(3):
            if name=='menu':
                master,fd=pty.openpty();fcntl.ioctl(fd,termios.TIOCSWINSZ,struct.pack('HHHH',40,90,0,0));os.write(master,b'0\n')
            else: fd=os.open(os.devnull,os.O_RDWR)
            subprocess.run([helper,str(d/'rss.txt'),exe,*args],env=env,stdin=fd,stdout=fd,stderr=fd,check=True);os.close(fd)
            if name=='menu': os.close(master)
            rss.append(int((d/'rss.txt').read_text()))
        out[name]=[round(statistics.median(times),3),int(statistics.median(rss))]
    print(json.dumps(dict(bytes=os.stat(exe).st_size,measurements=out),indent=2))
