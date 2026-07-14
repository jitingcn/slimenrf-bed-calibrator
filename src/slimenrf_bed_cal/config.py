from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum
from math import ceil
from pathlib import Path
from typing import Final

import typer

from slimenrf_bed_cal.calibration import AdaptiveBedConfig, TargetWaitConfig
from slimenrf_bed_cal.final_stage import FinalStageConfig
from slimenrf_bed_cal.hid_temperature import HidSelector
from slimenrf_bed_cal.receiver_serial import TCAL_AUTO_OFF_COMMAND, ReceiverSerialSettings

DEFAULT_START_TEMP: Final = 25
DEFAULT_END_TEMP: Final = 45
DEFAULT_TOLERANCE_C: Final = 2.0
DEFAULT_HOLD_SECONDS: Final = 120
DEFAULT_DISCOVER_SECONDS: Final = 5.0
DEFAULT_STALE_SECONDS: Final = 5.0
DEFAULT_FINAL_TRACKER_MIN_C: Final = 42.0
DEFAULT_FINAL_HOLD_SECONDS: Final = 180
DEFAULT_RECEIVER_SERIAL_PORT: Final = "/dev/ttyACM0"
DEFAULT_ADAPTIVE_BED_LEAD_C: Final = 3
DEFAULT_ADAPTIVE_BED_STEP_C: Final = 1
DEFAULT_ADAPTIVE_STEP_SECONDS: Final = 60.0
DEFAULT_ADAPTIVE_RATE_WINDOW_SECONDS: Final = 60.0
DEFAULT_ADAPTIVE_MAX_RISE_C_PER_HOLD: Final = 1.0
DEFAULT_RAMP_STEP_SECONDS: Final = 180
DEFAULT_RAMP_HOLD_SECONDS: Final = 300


class Mode(StrEnum):
    READ_TEMP = "read-temp"
    CALIBRATE = "calibrate"
    PRINTER_STATUS = "printer-status"
    SET_BED = "set-bed"
    RAMP = "ramp"


@dataclass(frozen=True, slots=True)
class RunConfig:
    start_temp: int
    end_temp: int
    discover_seconds: float
    debug_interval: float
    tracker_ids: frozenset[int] | None
    hid_selector: HidSelector
    target_wait: TargetWaitConfig
    final_stage: FinalStageConfig
    receiver_serial: ReceiverSerialSettings
    csv_path: Path | None
    turn_off: bool


@dataclass(frozen=True, slots=True)
class CliConfigInput:
    start_temp: int
    end_temp: int
    discover_seconds: float
    debug_interval: float
    tracker_ids: str
    device_index: int | None
    hid_serial: str | None
    hid_path: str | None
    tolerance_c: float
    hold_seconds: int
    stale_seconds: float
    csv_path: Path | None
    final_tcal_auto_off: bool
    final_bed_temp: int
    final_bed_tolerance_c: float
    final_tracker_min_c: float
    final_hold_seconds: int
    status_poll_seconds: float
    receiver_serial_port: str
    receiver_serial_baud: int
    receiver_serial_read_seconds: float
    tcal_off_command: str
    adaptive_bed: bool
    adaptive_bed_lead_c: int
    adaptive_bed_step_c: int
    adaptive_step_seconds: float
    adaptive_rate_window_seconds: float
    adaptive_max_rise_c_per_hold: float
    dry_run: bool
    turn_off: bool


def require_text(value: str | None, name: str) -> str:
    if value is None or value.strip() == "":
        raise typer.BadParameter(f"{name} is required")
    return value.strip()


def parse_tracker_ids(raw: str) -> frozenset[int] | None:
    text = raw.strip().lower()
    if text in ("", "all"):
        return None
    result: set[int] = set()
    for part in text.split(","):
        try:
            result.add(int(part.strip()))
        except ValueError as exc:
            raise typer.BadParameter("--tracker-ids must be 'all' or comma-separated integers") from exc
    return frozenset(result)


def build_run_config(raw: CliConfigInput) -> RunConfig:
    return RunConfig(
        start_temp=raw.start_temp,
        end_temp=raw.end_temp,
        discover_seconds=raw.discover_seconds,
        debug_interval=raw.debug_interval,
        tracker_ids=parse_tracker_ids(raw.tracker_ids),
        hid_selector=HidSelector(raw.device_index, raw.hid_serial, raw.hid_path),
        target_wait=TargetWaitConfig(
            tolerance_c=raw.tolerance_c,
            hold_seconds=raw.hold_seconds,
            stale_seconds=raw.stale_seconds,
            debug_interval=raw.debug_interval,
            adaptive_bed=AdaptiveBedConfig(
                enabled=raw.adaptive_bed,
                max_lead_c=raw.adaptive_bed_lead_c,
                step_c=raw.adaptive_bed_step_c,
                step_seconds=raw.adaptive_step_seconds,
                rate_window_seconds=raw.adaptive_rate_window_seconds,
                max_rise_c_per_second=raw.adaptive_max_rise_c_per_hold / max(1, raw.hold_seconds),
            ),
        ),
        final_stage=FinalStageConfig(
            enabled=raw.final_tcal_auto_off,
            bed_temp=raw.final_bed_temp,
            bed_tolerance_c=raw.final_bed_tolerance_c,
            tracker_min_c=raw.final_tracker_min_c,
            hold_seconds=raw.final_hold_seconds,
            status_poll_seconds=raw.status_poll_seconds,
        ),
        receiver_serial=ReceiverSerialSettings(
            port=raw.receiver_serial_port,
            baud=raw.receiver_serial_baud,
            timeout_s=1.0,
            read_seconds=raw.receiver_serial_read_seconds,
            command=raw.tcal_off_command,
            dry_run=raw.dry_run,
        ),
        csv_path=raw.csv_path,
        turn_off=raw.turn_off,
    )


def initial_target(start_temp: int, end_temp: int, average_temp_c: float) -> int:
    return min(end_temp, max(start_temp, ceil(average_temp_c)))


def default_cli_config_input() -> CliConfigInput:
    return CliConfigInput(
        start_temp=DEFAULT_START_TEMP,
        end_temp=DEFAULT_END_TEMP,
        discover_seconds=DEFAULT_DISCOVER_SECONDS,
        debug_interval=5.0,
        tracker_ids="all",
        device_index=None,
        hid_serial=None,
        hid_path=None,
        tolerance_c=DEFAULT_TOLERANCE_C,
        hold_seconds=DEFAULT_HOLD_SECONDS,
        stale_seconds=DEFAULT_STALE_SECONDS,
        csv_path=None,
        final_tcal_auto_off=True,
        final_bed_temp=DEFAULT_END_TEMP,
        final_bed_tolerance_c=0.0,
        final_tracker_min_c=DEFAULT_FINAL_TRACKER_MIN_C,
        final_hold_seconds=DEFAULT_FINAL_HOLD_SECONDS,
        status_poll_seconds=2.0,
        receiver_serial_port=DEFAULT_RECEIVER_SERIAL_PORT,
        receiver_serial_baud=115200,
        receiver_serial_read_seconds=2.0,
        tcal_off_command=TCAL_AUTO_OFF_COMMAND,
        adaptive_bed=True,
        adaptive_bed_lead_c=DEFAULT_ADAPTIVE_BED_LEAD_C,
        adaptive_bed_step_c=DEFAULT_ADAPTIVE_BED_STEP_C,
        adaptive_step_seconds=DEFAULT_ADAPTIVE_STEP_SECONDS,
        adaptive_rate_window_seconds=DEFAULT_ADAPTIVE_RATE_WINDOW_SECONDS,
        adaptive_max_rise_c_per_hold=DEFAULT_ADAPTIVE_MAX_RISE_C_PER_HOLD,
        dry_run=False,
        turn_off=True,
    )
