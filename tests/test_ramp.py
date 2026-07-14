from __future__ import annotations

import pytest
from rich.console import Console

from slimenrf_bed_cal.ramp import BedRampConfig, RampConfigError, RampSession, build_ramp_steps, run_bed_ramp


class FakePrinter:
    def __init__(self) -> None:
        self.calls: list[str] = []

    def set_nozzle(self, temp_c: int) -> None:
        self.calls.append(f"nozzle:{temp_c}")

    def set_bed(self, temp_c: int) -> None:
        self.calls.append(f"bed:{temp_c}")

    def turn_off_heat(self) -> None:
        self.calls.append("off")


class FakeSleeper:
    def __init__(self) -> None:
        self.seconds: list[int] = []

    def sleep(self, seconds: int) -> None:
        self.seconds.append(seconds)


def test_build_ramp_steps_when_range_is_valid() -> None:
    config = BedRampConfig(start_temp=25, end_temp=27, step_seconds=180, hold_seconds=300, dry_run=False)

    assert build_ramp_steps(config) == [(25, 180), (26, 180), (27, 300)]


def test_build_ramp_steps_when_start_exceeds_end() -> None:
    config = BedRampConfig(start_temp=28, end_temp=27, step_seconds=180, hold_seconds=300, dry_run=False)

    with pytest.raises(RampConfigError, match="start temperature"):
        build_ramp_steps(config)


def test_build_ramp_steps_when_end_exceeds_safe_limit() -> None:
    config = BedRampConfig(start_temp=25, end_temp=121, step_seconds=180, hold_seconds=300, dry_run=False)

    with pytest.raises(RampConfigError, match="safe range"):
        build_ramp_steps(config)


def test_run_bed_ramp_when_dry_run_skips_sleep() -> None:
    printer = FakePrinter()
    sleeper = FakeSleeper()
    config = BedRampConfig(start_temp=25, end_temp=26, step_seconds=180, hold_seconds=300, dry_run=True)

    run_bed_ramp(RampSession(printer=printer, console=Console(), config=config, sleeper=sleeper.sleep))

    assert printer.calls == ["nozzle:0", "bed:25", "bed:26", "off"]
    assert sleeper.seconds == []


def test_run_bed_ramp_when_live_records_waits() -> None:
    printer = FakePrinter()
    sleeper = FakeSleeper()
    config = BedRampConfig(start_temp=25, end_temp=26, step_seconds=180, hold_seconds=300, dry_run=False)

    run_bed_ramp(RampSession(printer=printer, console=Console(), config=config, sleeper=sleeper.sleep))

    assert printer.calls == ["nozzle:0", "bed:25", "bed:26", "off"]
    assert sleeper.seconds == [180, 300]
