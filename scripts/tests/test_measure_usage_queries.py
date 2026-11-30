"""Exercise persisted evidence when an otherwise successful runner omits cases."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import tempfile
import shutil
from types import SimpleNamespace
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).resolve().parents[1] / 'measure-usage-queries.py'


class EvidenceVerdictTests(unittest.TestCase):
    def run_launcher(self, cases, sample=None):
        spec = importlib.util.spec_from_file_location('usage_query_launcher', SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        lines = ['USAGE_QUERY_SAMPLE ' + json.dumps({**dict(zip(
            ('cache', 'operation', 'days', 'repeat'), case)),
            'elapsed_ms': 1, 'peak_rss_kib': 1024}) + '\n' for case in cases]
        child = SimpleNamespace(stdout=io.StringIO(''.join(lines)), wait=lambda: 0)
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / 'unused-test-runner'
            binary.write_bytes(b'fixture executable identity')
            artifact = json.dumps({'executable': str(binary), 'target': {'name': 'usage_core'}})
            output = Path(directory) / 'evidence.jsonl'
            arguments = [str(SCRIPT), '--fixture', str(Path(directory) / 'synthetic'),
                         '--output', str(output)]
            if sample:
                arguments += ['--sample', sample]
            with patch.object(module.sys, 'argv', arguments), \
                    patch.object(module.platform, 'system', return_value='Linux'), \
                    patch.object(module.subprocess, 'run', return_value=SimpleNamespace(stdout=artifact)), \
                    patch.object(module.subprocess, 'Popen', return_value=child), \
                    contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                try:
                    module.main()
                    failed = False
                except (RuntimeError, SystemExit):
                    failed = True
            records = [json.loads(line) for line in output.read_text().splitlines()]
        return failed, records[-1]

    def test_build_identity_changes_with_source_even_when_mtime_is_preserved(self):
        spec = importlib.util.spec_from_file_location('usage_query_launcher', SCRIPT)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / 'baseline'
            crate = root / 'crates/usage-core'
            crate.mkdir(parents=True)
            for name in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml'):
                (root / name).write_text('fixture')
            (crate / 'Cargo.toml').write_text('fixture')
            (crate / 'src').mkdir()
            source = crate / 'src/lib.rs'
            source.write_text('pub const VALUE: u8 = 1;')
            original = module.build_identity(root)
            stamp = source.stat()
            source.write_text('pub const VALUE: u8 = 2;')
            os.utime(source, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))
            changed = module.build_identity(root)
            self.assertNotEqual(original, changed)
            catalog = crate / 'src/claude_prices.json'
            catalog.write_text('{"price":1}')
            before_catalog = module.build_identity(root)
            stamp = catalog.stat()
            catalog.write_text('{"price":2}')
            os.utime(catalog, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))
            changed = module.build_identity(root)
            self.assertNotEqual(before_catalog, changed)
            other = Path(directory) / 'corrected'
            shutil.copytree(root, other)
            self.assertNotEqual(changed, module.build_identity(other))

    @staticmethod
    def matrix():
        return [(cache, operation, days, repeat)
                for cache in ('cold', 'warm')
                for operation, days in (('day', 7), ('day', 30), ('day', 90), ('day', 365),
                                        ('hour', 365), ('titlebar', 30), ('combined', 365))
                for repeat in (1, 2, 3)]

    def test_zero_or_missing_cases_cannot_persist_success(self):
        for cases in ([], self.matrix()[:-1]):
            with self.subTest(samples=len(cases)):
                failed, verdict = self.run_launcher(cases)
                self.assertTrue(failed)
                self.assertFalse(verdict['passed'])

    def test_duplicate_case_cannot_replace_a_missing_case(self):
        cases = self.matrix()
        cases[-1] = cases[0]
        failed, verdict = self.run_launcher(cases)
        self.assertTrue(failed)
        self.assertFalse(verdict['passed'])

    def test_complete_matrix_persists_success(self):
        failed, verdict = self.run_launcher(self.matrix())
        self.assertFalse(failed)
        self.assertTrue(verdict['passed'])

    def test_diagnostic_requires_the_requested_case(self):
        requested = 'warm:day:365:1'
        failed, verdict = self.run_launcher([('warm', 'day', 30, 1)], requested)
        self.assertTrue(failed)
        self.assertFalse(verdict['passed'])
        failed, verdict = self.run_launcher([('warm', 'day', 365, 1)], requested)
        self.assertFalse(failed)
        self.assertTrue(verdict['passed'])


if __name__ == '__main__':
    unittest.main()
