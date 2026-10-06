"""Focused kernel-process/file-lock checks for the owned Linux fixture harness."""
import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

spec=importlib.util.spec_from_file_location('actual_update_fixture',Path(__file__).with_name('actual-update-e2e.py'))
fixture=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixture)


@unittest.skipUnless(sys.platform=='linux' and Path('/.dockerenv').is_file(),'Requires an owned Linux guest; no host process fixtures')
class FixtureProcessTests(unittest.TestCase):
    def test_rollback_phase_is_not_helper_exit_or_store_release(self):
        import fcntl
        with tempfile.TemporaryDirectory(prefix='orbi-owned-lock-test-') as temporary:
            root=Path(temporary)
            source="import fcntl,pathlib,sys,time\nf=open(sys.argv[1],'w');fcntl.flock(f,fcntl.LOCK_EX)\npathlib.Path(sys.argv[2]).write_text('rolling-back')\nprint('ready',flush=True)\ntime.sleep(.75)\n"
            child=subprocess.Popen([sys.executable,'-c',source,str(root/'store.lock'),str(root/'phase')],stdout=subprocess.PIPE,text=True)
            try:
                self.assertEqual(child.stdout.readline().strip(),'ready')
                self.assertEqual((root/'phase').read_text(),'rolling-back')
                with (root/'store.lock').open('r+') as recovery:
                    with self.assertRaises(BlockingIOError):
                        fcntl.flock(recovery,fcntl.LOCK_EX|fcntl.LOCK_NB)
                    fixture.wait_owned_helper_exit(child.pid,5)
                    fcntl.flock(recovery,fcntl.LOCK_EX|fcntl.LOCK_NB)
                    fcntl.flock(recovery,fcntl.LOCK_UN)
                self.assertEqual(child.wait(timeout=5),0)
            finally:
                if child.poll() is None:
                    child.kill();child.wait(timeout=5)
                child.stdout.close()

    def test_owned_stop_returns_only_after_kernel_exit(self):
        child=subprocess.Popen([sys.executable,'-c','import time;time.sleep(20)'])
        try:
            fixture.owned_stop(child.pid,Path(sys.executable))
            self.assertIsNotNone(child.poll())
            self.assertLess(child.wait(timeout=5),0)
        finally:
            if child.poll() is None:
                child.kill();child.wait(timeout=5)


if __name__=='__main__':
    unittest.main()
