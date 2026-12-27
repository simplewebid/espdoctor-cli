"""Offline N8-only build using the pinned Arduino package's compiler/link recipes.
Never uses another project's objects or opens a port. Output is not an upload bundle.
"""
import concurrent.futures
import hashlib
import json
from pathlib import Path
import shlex
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
agent = root / 'firmware/espdoctor-agent'
cache = Path.home() / '.platformio'
f = cache / 'packages/framework-arduinoespressif32'
sdk = f / 'tools/sdk/esp32s3'
core = f / 'cores/esp32'
wire = f / 'libraries/Wire/src'
out = root / 'target/firmware/s3-n8'
out.mkdir(parents=True, exist_ok=True)
board = json.loads((cache / 'platforms/espressif32/boards/esp32-s3-devkitc-1.json').read_text())
platform = json.loads((cache / 'platforms/espressif32/platform.json').read_text())['version']
framework = json.loads((f / 'package.json').read_text())['version']
if (platform, framework, board['upload']['flash_size'], board['build']['arduino']['partitions']) != ('6.4.0', '3.20011.230801', '8MB', 'default_8MB.csv') or 'No PSRAM' not in board['name']:
    sys.exit('Pinned S3 N8 package/board metadata mismatch')
prefix = str(cache / 'packages/toolchain-xtensa-esp32s3/bin/xtensa-esp32s3-elf-')
props = dict(line.split('=', 1) for line in (f/'platform.txt').read_text().splitlines() if '=' in line and not line.startswith('#'))
def flags(key):
    return shlex.split(props['compiler.' + key + '.esp32s3'].replace('{compiler.sdk.path}', str(sdk)))
common = flags('cpreprocessor.flags')
common = ['-DMBEDTLS_CONFIG_FILE="mbedtls/esp_config.h"' if v.startswith('-DMBEDTLS_CONFIG_FILE=') else '-DIDF_VER="v4.4.5"' if v.startswith('-DIDF_VER=') else v for v in common]
common += ['-I'+str(p) for p in (sdk/'qio_qspi/include',core,f/'variants/esp32s3',wire,agent/'include')]
common += ['-Os','-DARDUINO_ARCH_ESP32','-DARDUINO=10819','-DF_CPU=240000000L','-DARDUINO_BOARD="ESP32S3_DEV"','-DARDUINO_VARIANT="esp32s3"','-DARDUINO_PARTITION_default_8MB',*board['build']['extra_flags']]
def compile_one(src):
    lang = src.suffix[1:]; obj = out/(src.parent.name+'-'+src.name+'.o')
    print('compile',src.name,flush=True)
    subprocess.run([prefix+('g++' if lang=='cpp' else 'gcc'), *common,*flags(lang+'.flags'),src,'-o',obj],check=True)
    return obj
sources = sorted(s for s in core.iterdir() if s.suffix in ('.cpp','.c','.S'))
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
    objects=list(pool.map(compile_one,sources))
archive=out/'core.a'; archive.unlink(missing_ok=True)
subprocess.run([prefix+'ar','rcs',archive,*objects],check=True)
elf=out/'firmware.elf'; image=out/'firmware.bin'; image.unlink(missing_ok=True)
subprocess.run([prefix+'g++',*['-L'+str(sdk/p) for p in ('ld','lib','qio_qspi')],*flags('c.elf.flags'),'-Wl,--start-group',compile_one(agent/'src/main.cpp'),compile_one(wire/'Wire.cpp'),archive,*flags('c.elf.libs'),'-Wl,--end-group','-Wl,-EL','-o',elf],check=True)
metadata={'board':board['name'],'platform':platform,'framework_package':framework,'memory':'qio_qspi, PSRAM disabled','partitions':'default_8MB.csv','compiler':subprocess.check_output([prefix+'g++','--version'],text=True).splitlines()[0],'artifacts':{}}
def record(path):
    metadata['artifacts'][path.name]={'bytes':path.stat().st_size,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}; (out/'metadata.json').write_text(json.dumps(metadata,indent=2)+'\n'); print(path,metadata['artifacts'][path.name],flush=True)
record(elf)
tool=cache/'packages/tool-esptoolpy/esptool.py'
subprocess.run([sys.executable,tool,'--chip','esp32s3','elf2image','--flash_mode','dio','--flash_freq','80m','--flash_size','8MB','-o',image,elf],check=True)
subprocess.run([sys.executable,tool,'--chip','esp32s3','image_info',image],check=True); record(image)
# Generate matching support images, but never combine them or access a device.
import shutil
boot=out/'bootloader.bin'
subprocess.run([sys.executable,tool,'--chip','esp32s3','elf2image','--flash_mode','dio','--flash_freq','80m','--flash_size','8MB','-o',boot,sdk/'bin/bootloader_qio_80m.elf'],check=True)
record(boot)
part=out/'partitions.bin';subprocess.run([sys.executable,f/'tools/gen_esp32part.py',f/'tools/partitions/default_8MB.csv',part],check=True);record(part)
boot_app=out/'boot_app0.bin';shutil.copyfile(f/'tools/partitions/boot_app0.bin',boot_app);record(boot_app)
