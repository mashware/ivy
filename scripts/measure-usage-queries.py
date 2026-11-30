#!/usr/bin/env python3
"""Build first, then run the opt-in usage guard without Cargo distorting its samples.

Seed only an exclusively owned NEW directory with --seed. Retain it for later comparisons:
  python3 /path/to/ivy/scripts/measure-usage-queries.py --fixture /owned/new-cache --seed
  python3 /path/to/ivy/scripts/measure-usage-queries.py --fixture /owned/new-cache --output /owned/results.jsonl
Measurements require Linux persistent storage; tmpfs does not establish storage IO cost.
The fixture contains invented normalized events, not imported user history. Nothing is deleted.
Benchmark builds use a checkout/content-specific directory beneath the selected target directory.
"""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time


def build_identity(root):
    digest = hashlib.sha256(str(root).encode() + b'\0')
    paths = [root / name for name in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml')]
    crate = root / 'crates/usage-core'
    paths += [crate / 'Cargo.toml', *sorted(path for path in (crate / 'src').rglob('*') if path.is_file())]
    if (crate / 'build.rs').is_file():
        paths.append(crate / 'build.rs')
    for path in paths:
        digest.update(str(path.relative_to(root)).encode() + b'\0')
        digest.update(path.read_bytes() + b'\0')
    return digest.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fixture', type=Path, required=True)
    parser.add_argument('--seed', action='store_true', help='create and populate a new synthetic fixture')
    parser.add_argument('--output', type=Path, help='new JSONL evidence file; refuses overwrite')
    parser.add_argument('--target-dir', type=Path, help='parent for isolated benchmark builds; existing artifacts are preserved')
    parser.add_argument('--sample', help='one diagnostic case, e.g. cold:day:365:1; not a complete acceptance matrix')
    args = parser.parse_args()
    if args.sample and args.seed:
        parser.error('--sample and --seed cannot be combined')
    if args.sample:
        parts = args.sample.split(':')
        try:
            if len(parts) != 4:
                raise ValueError('expected cache:operation:days:repeat')
            expected = {(parts[0], parts[1], int(parts[2]), int(parts[3]))}
        except ValueError as error:
            parser.error(str(error))
    else:
        expected = {(cache, operation, days, repeat)
                    for cache in ('cold', 'warm')
                    for operation, days in (('day', 7), ('day', 30), ('day', 90), ('day', 365),
                                            ('hour', 365), ('titlebar', 30), ('combined', 365))
                    for repeat in (1, 2, 3)}
    if not args.fixture.is_absolute():
        parser.error('--fixture must be absolute')
    if not args.seed and platform.system() != 'Linux':
        parser.error('OS-cache/RSS measurement is Linux-only; native platform evidence is separate')
    root = Path(__file__).resolve().parent.parent
    identity = build_identity(root)
    target = (args.target_dir or root / 'target').resolve() / 'usage-query-guard' / identity
    command = ['cargo', 'test', '--manifest-path', str(root / 'Cargo.toml'), '-p', 'usage-core',
               '--release', '--offline', '--no-run', '--message-format=json', '--target-dir', str(target)]
    build = subprocess.run(command, stdout=subprocess.PIPE, text=True, check=True)
    binaries = []
    for line in build.stdout.splitlines():
        item = json.loads(line)
        if item.get('executable') and item.get('target', {}).get('name') == 'usage_core':
            binaries.append(item['executable'])
    if len(binaries) != 1:
        raise RuntimeError(f'expected one usage-core test executable, found {len(binaries)}')
    operation = 'query_fixture::seed_fixture' if args.seed else 'query_ceiling::measure_existing_fixture'
    environment = os.environ.copy()
    environment['IVY_USAGE_QUERY_FIXTURE'] = str(args.fixture)
    environment.pop('IVY_USAGE_QUERY_SAMPLE', None)
    if args.sample:
        environment['IVY_USAGE_QUERY_SAMPLE'] = args.sample
    fingerprint = hashlib.sha256()
    for relative in ['ledger.rs', 'collector/summary.rs', 'pricing.rs', 'claude_prices.json']:
        fingerprint.update((root / 'crates/usage-core/src' / relative).read_bytes())
    evidence = args.output.open('x') if args.output else None
    try:
        def record(item):
            if evidence:
                evidence.write(json.dumps(item) + '\n')
                evidence.flush()
        record({'type': 'environment', 'utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
                'platform': platform.platform(), 'timezone': time.tzname,
                'fixture': str(args.fixture), 'source_sha256': fingerprint.hexdigest(),
                'build_input_sha256': identity, 'build_directory': str(target),
                'executable_sha256': hashlib.sha256(Path(binaries[0]).read_bytes()).hexdigest(),
                'cache_definition': 'fresh process/private pager per sample; mincore-verified owned-file OS-cold or fully OS-warm; device caches not reset',
                'headroom_limit_ms': 15000, 'peak_rss_limit_kib': 65536,
                'diagnostic_case': args.sample, 'acceptance_matrix': not args.seed and args.sample is None})
        process = subprocess.Popen([binaries[0], f'collector::{operation}', '--exact', '--ignored', '--nocapture'],
                                   env=environment, stdout=subprocess.PIPE, text=True)
        assert process.stdout is not None
        samples = 0
        cases = set()
        for line in process.stdout:
            if line.startswith('USAGE_QUERY_'):
                tag, body = line.split(' ', 1)
                item = json.loads(body)
                record({'type': tag.removeprefix('USAGE_QUERY_').lower(), **item})
                if tag == 'USAGE_QUERY_SAMPLE':
                    samples += 1
                    cases.add((item.get('cache'), item.get('operation'),
                               item.get('days'), item.get('repeat')))
                    print(f"{item['cache']} {item['operation']} {item['days']}d #{item['repeat']}: "
                          f"{item['elapsed_ms']:.2f}ms, {item['peak_rss_kib']}KiB", flush=True)
            else:
                print(line, end='', file=sys.stderr)
        result = process.wait()
        complete = args.seed or (samples == len(expected) and cases == expected)
        record({'type': 'verdict', 'passed': result == 0 and complete, 'samples': samples,
                'complete': complete, 'exit_code': result})
        if not complete:
            print(f'incomplete or mismatched matrix: {samples}/{len(expected)} samples', file=sys.stderr)
        if result or not complete:
            raise SystemExit(result or 1)
    finally:
        if evidence:
            evidence.close()


if __name__ == '__main__':
    main()
