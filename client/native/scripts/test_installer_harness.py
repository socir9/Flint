"""A launcher exit must not stand in for the temporary uninstaller's lock release."""
import ctypes
import importlib.util
import os
from pathlib import Path
import tempfile
import threading
import time
import unittest

spec=importlib.util.spec_from_file_location('installer_idle_harness',Path(__file__).with_name('actual-update-e2e.py'))
harness=importlib.util.module_from_spec(spec);spec.loader.exec_module(harness)


@unittest.skipUnless(os.name=='nt','Actual Windows whole-file lock required')
class InstallerIdleTests(unittest.TestCase):
    def setUp(self):
        self.kernel=ctypes.WinDLL('kernel32',use_last_error=True)
        self.kernel.CreateFileW.restype=ctypes.c_void_p
        self.kernel.CreateFileW.argtypes=[ctypes.c_wchar_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_void_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_void_p]
        self.kernel.CloseHandle.argtypes=[ctypes.c_void_p]
        for name in ['LockFile','UnlockFile']:
            getattr(self.kernel,name).argtypes=[ctypes.c_void_p,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_ulong,ctypes.c_ulong]

    def held(self,root):
        path=root/'.orbitchat-install.lock';path.write_bytes(b'')
        handle=self.kernel.CreateFileW(str(path),0xC0000000,7,None,3,0x80,None)
        self.assertNotIn(handle,[None,ctypes.c_void_p(-1).value])
        self.assertTrue(self.kernel.LockFile(handle,0,0,0xFFFFFFFF,0xFFFFFFFF))
        return handle

    def test_success_waits_for_actual_lock_release_instead_of_launcher_exit(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary);handle=self.held(root)
            timer=threading.Timer(.3,lambda:self.kernel.UnlockFile(handle,0,0,0xFFFFFFFF,0xFFFFFFFF))
            timer.start()
            try:
                started=time.monotonic()
                harness.wait_windows_installation_idle(root,seconds=3)
                elapsed=time.monotonic()-started
            finally:
                timer.join();self.kernel.CloseHandle(handle)
            self.assertGreaterEqual(elapsed,.25)
            self.assertLess(elapsed,3)

    def test_busy_installation_times_out_without_unlocking_another_owners_handle(self):
        with tempfile.TemporaryDirectory() as temporary:
            root=Path(temporary);handle=self.held(root)
            try:
                with self.assertRaises(TimeoutError):
                    harness.wait_windows_installation_idle(root,seconds=.1)
            finally:
                self.kernel.UnlockFile(handle,0,0,0xFFFFFFFF,0xFFFFFFFF)
                self.kernel.CloseHandle(handle)
            harness.wait_windows_installation_idle(root,seconds=.1)


if __name__=='__main__':unittest.main()
