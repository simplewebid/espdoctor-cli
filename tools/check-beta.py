"""Local source release gates. Offline; no GitHub API or credentials needed."""
import re, subprocess, xml.etree.ElementTree as ET
from pathlib import Path
root=Path(__file__).resolve().parents[1]
for p in [*root.glob('*.md'),*root.glob('docs/*.md'),*root.glob('firmware/*/*.md')]:
    for link in re.findall(r'\]\(([^ )]+)\)',p.read_text()):
        if link.startswith(('https://','http://','#')):continue
        assert (p.parent/link.split('#')[0]).exists(),(p.name,link)
for p in (root/'assets').glob('*.svg'):ET.parse(p)
assert (root/'assets/terminal-preview.png').read_bytes().startswith(b'\x89PNG\r\n\x1a\n')
files=[*root.glob('.github/workflows/*.yml'),*root.glob('.github/ISSUE_TEMPLATE/*.yml')];subprocess.run(['ruby','-ryaml','-e','ARGV.each { |f| YAML.parse_file(f) }',*files],check=True)
for p in root.glob('.github/workflows/*.yml'):
    s=p.read_text();assert 'contents: read' in s and 'pull_request_target' not in s and 'secrets.' not in s
    for action in re.findall(r'uses:\s*(\S+)',s):assert re.fullmatch(r'actions/(checkout|upload-artifact)@[a-f0-9]{40}',action)
assert 'publish = false' in (root/'Cargo.toml').read_text();print('Relative documentation links, assets, YAML syntax and workflow permission/pin checks: OK')
