"""Compatibility entry point for the complete Rust portable-package acceptance."""
from pathlib import Path
import runpy
runpy.run_path(str(Path(__file__).with_name('verify-portable-runtime.py')),run_name='__main__')
