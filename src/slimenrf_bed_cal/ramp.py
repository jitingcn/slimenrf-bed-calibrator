from __future__ import annotations

import time
from collections.abc import Callable
from dataclasses import dataclass
from typing import Protocol, override

from rich.console import Console
from rich.table import Table

from slimenrf_bed_cal.bambu import MAX_BED_TEMP_C, MIN_BED_TEMP_C


class BedRampController(Protocol):
    def set_nozzle(self, temp_c: int) -> None: ...

    def set_bed(self, temp_c: int) -> None: ...

    def turn_off_heat(self) -> None: ...


@dataclass(frozen=True, slots=True)
class BedRampConfig:
    start_temp: int
    end_temp: int
    step_seconds: int
    hold_seconds: int
    dry_run: bool


@dataclass(frozen=True, slots=True)
class RampConfigError(Exception):
    reason: str

    @override
    def __str__(self) -> str:
        return self.reason


@dataclass(frozen=True, slots=True)
class RampSession:
    printer: BedRampController
    console: Console
    config: BedRampConfig
    sleeper: Callable[[int], None] = time.sleep


def build_ramp_steps(config: BedRampConfig) -> list[tuple[int, int]]:
    if config.start_temp > config.end_temp:
        raise RampConfigError(f"start temperature {config.start_temp}C must be <= end temperature {config.end_temp}C")
    if config.start_temp < MIN_BED_TEMP_C or config.end_temp > MAX_BED_TEMP_C:
        raise RampConfigError(f"bed ramp is outside safe range {MIN_BED_TEMP_C}..{MAX_BED_TEMP_C}C")
    steps = [(temp_c, config.step_seconds) for temp_c in range(config.start_temp, config.end_temp)]
    steps.append((config.end_temp, config.hold_seconds))
    return steps


def print_ramp_schedule(console: Console, steps: list[tuple[int, int]]) -> None:
    table = Table(title="Bed ramp schedule")
    table.add_column("Step", justify="right")
    table.add_column("Target")
    table.add_column("Wait")
    for index, step in enumerate(steps, start=1):
        target_c, wait_seconds = step
        table.add_row(str(index), f"{target_c}C", f"{wait_seconds}s")
    console.print(table)


def run_bed_ramp(session: RampSession) -> None:
    steps = build_ramp_steps(session.config)
    print_ramp_schedule(session.console, steps)
    session.printer.set_nozzle(0)
    try:
        for target_c, wait_seconds in steps:
            session.console.print(f"[yellow]set bed target {target_c}C, wait {wait_seconds}s[/yellow]")
            session.printer.set_bed(target_c)
            if not session.config.dry_run:
                session.sleeper(wait_seconds)
    finally:
        session.console.print("[yellow]restore bed/nozzle off[/yellow]")
        session.printer.turn_off_heat()
