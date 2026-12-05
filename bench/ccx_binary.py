"""The reference CalculiX binary, shared by the bench harnesses and scripts/."""

import re
import subprocess
from pathlib import Path

DEFAULT_CCX = Path.home() / "micromamba/envs/calculix-bench/bin/ccx"


def ccx_version(ccx):
    """Version reported by `ccx -v` (e.g. "2.24"), or None if it cannot be determined.
    ccx -v exits non-zero, so the exit code is ignored."""
    try:
        out = subprocess.run([str(ccx), "-v"], capture_output=True, text=True).stdout
    except OSError:
        return None
    match = re.search(r"Version\s+(\S+)", out)
    return match.group(1) if match else None
