import os
from pathlib import Path

import pytest
from scripts import smoke_binaries


def test_smoke_checks_resolve_relative_distribution_path(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    distribution = tmp_path / "dist"
    distribution.mkdir()
    suffix = ".exe" if os.name == "nt" else ""
    for name in ("slime-bed-cal", "slime-bed-cal-gui"):
        distribution.joinpath(f"{name}{suffix}").touch()

    commands: list[list[str | Path]] = []

    def record_command(command: list[str | Path], _working_directory: Path) -> None:
        commands.append(command)

    monkeypatch.setattr(smoke_binaries, "_run_checked", record_command)
    monkeypatch.chdir(tmp_path)

    smoke_binaries.run_smoke_checks(Path("dist"))

    assert len(commands) == 3
    assert all(Path(command[0]).is_absolute() for command in commands)
