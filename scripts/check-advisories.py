#!/usr/bin/env python3
"""Check locked Cargo or resolved Gradle coordinates against OSV (Python 3.11+)."""
import argparse
import json
from pathlib import Path
import re
import time
import tomllib
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]


def inventory(platform):
    if platform == 'cargo':
        packages = tomllib.loads((ROOT / 'Cargo.lock').read_text())['package']
        return {'cargo': [p for p in packages if 'source' in p]}
    scopes = json.loads((ROOT / 'android/app/build/reports/advisory-inventory.json').read_text())
    wrapper = (ROOT / 'android/gradle/wrapper/gradle-wrapper.properties').read_text()
    version = re.search(r'gradle-([\d.]+)-(?:bin|all)\.zip', wrapper)[1]
    scopes['gradle'] = [{'name': 'org.gradle:gradle-core', 'version': version}]
    return scopes


def query(batch):
    request = Request('https://api.osv.dev/v1/querybatch',
                      data=json.dumps({'queries': batch}).encode(),
                      headers={'Content-Type': 'application/json'})
    for attempt in range(3):
        try:
            with urlopen(request, timeout=30) as response:
                results = json.load(response)['results']
            if len(results) != len(batch) or any('next_page_token' in r for r in results):
                raise ValueError('Incomplete OSV response')
            return results
        except OSError:
            if attempt == 2:
                raise
            time.sleep(2 ** attempt)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('platform', choices=['cargo', 'android'])
    args = parser.parse_args()
    ecosystem = 'crates.io' if args.platform == 'cargo' else 'Maven'
    failed = False
    for scope, packages in inventory(args.platform).items():
        blocking = scope in ('cargo', 'runtime', 'gradle')
        print(f'{scope}: {len(packages)} packages')
        for start in range(0, len(packages), 50):
            batch = [{'package': {'ecosystem': ecosystem, 'name': p['name']}, 'version': p['version']}
                     for p in packages[start:start + 50]]
            for pkg, result in zip(batch, query(batch)):
                ids = [v['id'] for v in result.get('vulns', [])]
                if ids:
                    failed |= blocking
                    level = 'error' if blocking else 'warning'
                    print(f"::{level}::{scope} {pkg['package']['name']} {pkg['version']}: {', '.join(ids)}")
    return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
