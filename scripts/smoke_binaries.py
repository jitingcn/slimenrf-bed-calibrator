from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path


def run_smoke_checks(dist_dir: Path) -> None:
    dist_dir = dist_dir.resolve()
    suffix = ".exe" if os.name == "nt" else ""
    cli = dist_dir / f"slime-bed-cal{suffix}"
    gui = dist_dir / f"slime-bed-cal-gui{suffix}"

    for executable in (cli, gui):
        if not executable.is_file():
            raise SystemExit(f"missing packaged executable: {executable}")

    with tempfile.TemporaryDirectory(prefix="slime-bed-cal-smoke-") as temporary_directory:
        working_directory = Path(temporary_directory)
        _run_checked([cli, "--help"], working_directory)
        _run_checked([gui, "--help"], working_directory)
        _run_checked(
            [cli, "--mode", "printer-status", "--access-code", "DUMMY_ACCESS_CODE", "--dry-run"],
            working_directory,
        )


def _run_checked(command: list[str | Path], working_directory: Path) -> None:
    _ = subprocess.run(command, check=True, cwd=working_directory)


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: smoke_binaries.py <distribution-directory>")
    run_smoke_checks(Path(sys.argv[1]))


if __name__ == "__main__":
    main()
