from __future__ import annotations

import time
from dataclasses import dataclass
from typing import Protocol

from rich.console import Console

from slimenrf_bed_cal.bambu import BambuSettings
from slimenrf_bed_cal.calibration import ReadinessCheck, ready_trackers
from slimenrf_bed_cal.cancellation import CancelCheck, never_cancelled, raise_if_cancelled
from slimenrf_bed_cal.csv_log import CsvWriter, write_sample
from slimenrf_bed_cal.hid_temperature import TemperatureReader, TempSample
from slimenrf_bed_cal.json_types import JsonObject, JsonValue


@dataclass(frozen=True, slots=True)
class FinalStageConfig:
    enabled: bool
    bed_temp: int
    bed_tolerance_c: float
    tracker_min_c: float
    hold_seconds: int
    status_poll_seconds: float


class BedStatusClient(Protocol):
    settings: BambuSettings
    latest_print: JsonObject

    def request_status(self, wait_seconds: float = 5.0) -> None: ...


@dataclass(frozen=True, slots=True)
class FinalStageSession:
    printer: BedStatusClient
    reader: TemperatureReader
    console: Console
    selected: frozenset[int]
    config: FinalStageConfig
    stale_seconds: float
    debug_interval: float
    writer: CsvWriter | None
    start_time: float
    cancel_check: CancelCheck = never_cancelled


def parse_report_temp(value: JsonValue | None) -> float | None:
    match value:  # noqa: RUF100  # noqa: MATCH_OK
        case bool():
            return None
        case int() | float():
            return float(value)
        case str():
            try:
                return float(value)
            except ValueError:
                return None
        case None | list() | dict():
            return None


def final_stage_ready(
    bed_temp_c: float | None,
    missing: list[int],
    cold: list[tuple[int, float]],
    config: FinalStageConfig,
) -> bool:
    bed_ready = bed_temp_c is not None and bed_temp_c >= config.bed_temp - config.bed_tolerance_c
    return bed_ready and not missing and not cold


def wait_for_final_stage(session: FinalStageSession) -> None:
    temps: dict[int, TempSample] = {}
    stable_since: float | None = None
    last_log = 0.0
    last_poll = 0.0
    while True:
        raise_if_cancelled(session.cancel_check)
        for sample in session.reader.read_samples(timeout_ms=500):
            if sample.tracker_id not in session.selected:
                continue
            temps[sample.tracker_id] = sample
            write_sample(session.writer, time.monotonic() - session.start_time, session.config.bed_temp, sample)
        now = time.monotonic()
        if now - last_poll >= session.config.status_poll_seconds:
            session.printer.request_status(wait_seconds=0.0)
            last_poll = now
        reported_bed = parse_report_temp(session.printer.latest_print.get("bed_temper"))
        bed_temp = session.config.bed_temp if session.printer.settings.dry_run else reported_bed
        readiness = ReadinessCheck(
            target_c=session.config.tracker_min_c,
            selected=session.selected,
            tolerance_c=0.0,
            stale_seconds=session.stale_seconds,
        )
        missing, cold = ready_trackers(readiness, temps)
        if final_stage_ready(bed_temp, missing, cold, session.config):
            if stable_since is None:
                stable_since = now
                message = (
                    f"[green]final stage ready[/green]; bed>={session.config.bed_temp}C "
                    f"trackers>={session.config.tracker_min_c:.1f}C, holding {session.config.hold_seconds}s"
                )
                session.console.print(message)
        else:
            stable_since = None
        hold_elapsed = 0.0 if stable_since is None else now - stable_since
        if now - last_log >= session.debug_interval:
            _print_final_status(session.console, bed_temp, hold_elapsed, temps, missing, cold, session.config)
            last_log = now
        if stable_since is not None and hold_elapsed >= session.config.hold_seconds:
            return


def _print_final_status(
    console: Console,
    bed_temp: float | None,
    hold_elapsed: float,
    temps: dict[int, TempSample],
    missing: list[int],
    cold: list[tuple[int, float]],
    config: FinalStageConfig,
) -> None:
    bed_text = "-" if bed_temp is None else f"{bed_temp:.1f}C"
    cold_text = ", ".join(f"{tid}:{temp:.1f}C" for tid, temp in cold)
    message = (
        f"[yellow]final target bed={config.bed_temp}C tracker>={config.tracker_min_c:.1f}C[/yellow] "
        f"hold={hold_elapsed:.0f}/{config.hold_seconds}s bed={bed_text} "
        f"missing={missing or '-'} cold={cold_text or '-'} temps={_format_temps(temps)}"
    )
    console.print(message)


def _format_temps(temps: dict[int, TempSample]) -> str:
    return ", ".join(f"{tracker_id}:{temps[tracker_id].temp_c:.1f}C" for tracker_id in sorted(temps)) or "-"
