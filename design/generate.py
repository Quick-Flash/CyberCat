#!/usr/bin/env python3
"""Generate shared cat appearance values for Hosyond and Android."""
import json
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
check = '--check' in sys.argv[1:]
def output(path, content):
    target = root / path
    if check:
        if not target.exists() or target.read_text() != content:
            raise SystemExit(f'{target} needs regeneration')
    else:
        target.write_text(content)

data = json.loads((root / 'design/cats.json').read_text())
coats = data['coats']
assert len(coats) == 12

cpp = ['// Generated from design/cats.json. Run design/generate.py after edits.', 'constexpr Appearance looks[] = {']
for coat in coats:
    rgb = lambda field: 'rgb(' + ', '.join(map(str, coat[field])) + ')'
    cpp.append('  {' + ', '.join([rgb('fur'), rgb('stripe'), rgb('eyes'), rgb('belly'),
                              'Marks::' + coat['markings'].title(), 'BellyType::' + coat['natural_belly'].title()]) + '},')
cpp += ['};']
for label, field in [('heads','body_heads'),('widths','body_widths'),('heights','body_heights')]:
    cpp.append(f'constexpr float {label}[] = {{' + ', '.join(map(str, data[field])) + '};')
output('firmware/CyberCat/cat_looks.h', '\n'.join(cpp) + '\n')

rust = ['// Generated from design/cats.json. Run design/generate.py after edits.',
        'pub struct CatLook { pub name: &\'static str, pub fur: [u8; 3], pub stripe: [u8; 3], pub eyes: [u8; 3], pub belly: [u8; 3], pub markings: &\'static str, pub natural_belly: &\'static str }',
        'pub const CAT_LOOKS: [CatLook; 12] = [']
for coat in coats:
    rust.append('    CatLook { name: "' + coat['name'] + '", ' + ', '.join(f'{key}: {coat[key]}' for key in ('fur','stripe','eyes','belly')) +
                f', markings: "{coat["markings"]}", natural_belly: "{coat["natural_belly"]}"' + ' },')
rust += ['];']
formatted = subprocess.run(['rustfmt', '--emit', 'stdout', '--edition', '2024'],
                           input='\n'.join(rust) + '\n', text=True, capture_output=True, check=True).stdout
output('app/src/cat_looks.rs', formatted)
