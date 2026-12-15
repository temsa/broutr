#!/usr/bin/env python3
"""Write CycloneDX 1.5 inventory and upstream notices for the Linux + Android release."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tomllib

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('output', type=Path)
parser.add_argument('--rust-notice', type=Path, required=True, help='Rust toolchain COPYRIGHT-library.html')
parser.add_argument('--compiler-rt-license', type=Path, required=True)
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
args.output.mkdir(parents=True, exist_ok=True)
meta = json.loads(subprocess.check_output(['cargo', 'metadata', '--locked', '--format-version', '1',
                                         '--filter-platform', 'x86_64-unknown-linux-gnu'], cwd=root))
lock = tomllib.loads((root / 'Cargo.lock').read_text())
checksums = {(p['name'], p['version']): p['checksum'] for p in lock['package'] if 'checksum' in p}
packages = {p['id']: p for p in meta['packages']}
refs = {i: 'pkg:cargo/' + p['name'] + '@' + p['version'] for i, p in packages.items()}
notices = ['broutr release — third-party notices\nSee LICENSE for original broutr materials.\n']
components, graph = [], []

def component(kind, name, version, ref, expr):
    return {'type': kind, 'name': name, 'version': version, 'bom-ref': ref,
            'licenses': [{'expression': expr}]}

for i, p in packages.items():
    if i == meta['resolve']['root']:
        continue
    expr = p['license'].replace('MIT/Apache-2.0', 'MIT OR Apache-2.0')
    c = component('library', p['name'], p['version'], refs[i], expr)
    c.update(purl=refs[i], hashes=[{'alg': 'SHA-256', 'content': checksums[p['name'], p['version']]}])
    components.append(c)
    files = sorted(f for f in Path(p['manifest_path']).parent.iterdir() if f.is_file() and
                   f.name.lower().startswith(('license', 'copying', 'copyright', 'notice')))
    if not files:
        raise SystemExit('Missing notices for ' + refs[i])
    for file in files:
        notices.append(f'\n==== {refs[i]} / {file.name} ====\n{file.read_text()}')

linux = refs[meta['resolve']['root']]
version = packages[meta['resolve']['root']]['version']
components.append(component('application', 'broutr Linux x86_64', version, linux, 'MIT'))
components.append(component('application', 'broutr Android', version, 'android-app', 'MIT'))
rust = subprocess.check_output(['rustc', '--version'], text=True).split()[1]
components.append(component('library', 'Rust standard library', rust, 'rust-std',
                            '(Apache-2.0 OR MIT) AND Unicode-3.0 AND (Apache-2.0 WITH LLVM-exception)'))
wrapper = (root / 'android/gradle/wrapper/gradle-wrapper.properties').read_text()
gradle_version = re.search(r'gradle-([\d.]+)-(?:bin|all)\.zip', wrapper)[1]
components.append(component('application', 'Gradle Wrapper (source distribution only)', gradle_version, 'wrapper', 'Apache-2.0'))
for node in meta['resolve']['nodes']:
    deps = [refs[d] for d in node['dependencies']]
    graph.append({'ref': refs[node['id']], 'dependsOn': sorted(deps + (['rust-std'] if refs[node['id']] == linux else []))})
app = component('application', 'broutr', version, 'release', 'MIT')
app['description'] = ('Inventory scope: Linux target-resolved Cargo dependencies (including build/proc macros) '
                      'and Rust standard library, Android application (no releaseRuntimeClasspath dependencies), '
                      'and Gradle wrapper shipped in source. OS libraries, SDK/build tools and test runners are not bundled.')
graph.extend([{'ref': 'release', 'dependsOn': [linux, 'android-app', 'wrapper']}, {'ref': 'android-app', 'dependsOn': []}])
bom = {'bomFormat': 'CycloneDX', 'specVersion': '1.5', 'version': 1, 'metadata': {'component': app},
       'components': components, 'dependencies': graph}
(args.output / 'broutr.cdx.json').write_text(json.dumps(bom, indent=2) + '\n')
for title, file in [('Rust Standard Library', args.rust_notice), ('compiler-rt', args.compiler_rt_license),
                    ('Gradle Wrapper', root/'third-party/gradle/LICENSE'), ('Gradle notice', root/'third-party/gradle/NOTICE')]:
    notices.append(f'\n==== {title} ====\n{file.read_text()}')
(args.output / 'THIRD-PARTY-NOTICES.txt').write_text('\n'.join(notices))
