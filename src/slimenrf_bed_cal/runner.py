from __future__ import annotations

import time
from collections.abc import Callable
from typing import Protocol

import typer
from rich.console import Console

from slimenrf_bed_cal.bambu import BambuBedClient
from slimenrf_bed_cal.calibration import TargetWaitSession, print_temp_table, read_for_seconds, wait_for_target
from slimenrf_bed_cal.cancellation import CancelCheck, never_cancelled, raise_if_cancelled
from slimenrf_bed_cal.config import RunConfig, initial_target
from slimenrf_bed_cal.csv_log import open_csv
from slimenrf_bed_cal.final_stage import FinalStageSession, wait_for_final_stage
from slimenrf_bed_cal.hid_temperature import TemperatureReader
from slimenrf_bed_cal.ramp import BedRampConfig, RampSession, run_bed_ramp
from slimenrf_bed_cal.receiver_serial import send_receiver_command

type CalibrationStageSink = Callable[[int, int], None]


def ignore_calibration_stage(_target_c: int, _end_target_c: int) -> None:
    return


class PrinterControl(Protocol):
    def connect(self) -> None: ...

    def set_nozzle(self, temp_c: int) -> None: ...

    def set_bed(self, temp_c: int) -> None: ...

    def request_status(self) -> None: ...

    def close(self) -> None: ...


def run_read_temp(
    reader: TemperatureReader,
    console: Console,
    config: RunConfig,
    read_seconds: float,
    cancel_check: CancelCheck = never_cancelled,
) -> None:
    temps = read_for_seconds(
        reader,
        console,
        read_seconds,
        config.tracker_ids,
        config.debug_interval,
        cancel_check,
    )
    print_temp_table(console, temps)


def run_printer_status(printer: BambuBedClient) -> None:
    printer.connect()
    try:
        printer.request_status()
    finally:
        printer.close()


def run_set_bed(
    printer: PrinterControl,
    temp_c: int,
    dry_run: bool = False,
    sleeper: Callable[[float], None] = time.sleep,
) -> None:
    printer.connect()
    try:
        printer.set_nozzle(0)
        printer.set_bed(temp_c)
        if not dry_run:
            sleeper(2.0)
        printer.request_status()
    finally:
        printer.close()


def run_printer_ramp(printer: BambuBedClient, console: Console, config: BedRampConfig) -> None:
    printer.connect()
    try:
        run_bed_ramp(RampSession(printer=printer, console=console, config=config))
    finally:
        printer.close()


def run_calibration(
    printer: BambuBedClient,
    reader: TemperatureReader,
    console: Console,
    config: RunConfig,
    cancel_check: CancelCheck = never_cancelled,
    stage_sink: CalibrationStageSink = ignore_calibration_stage,
) -> None:
    if config.start_temp > config.end_temp:
        raise typer.BadParameter("--start-temp must be <= --end-temp")
    discovered = read_for_seconds(
        reader,
        console,
        config.discover_seconds,
        config.tracker_ids,
        config.debug_interval,
        cancel_check,
    )
    selected = config.tracker_ids or frozenset(discovered)
    if not selected:
        raise typer.BadParameter("no tracker temperatures were seen during discovery")
    missing_selected = sorted(selected - frozenset(discovered))
    if missing_selected:
        raise typer.BadParameter(f"no temperature seen for selected trackers {missing_selected}")
    avg_temp = sum(discovered[tracker_id].temp_c for tracker_id in selected) / len(selected)
    actual_start = initial_target(config.start_temp, config.end_temp, avg_temp)
    console.print(f"[green]selected trackers[/green] {sorted(selected)} avg={avg_temp:.1f}C")
    if actual_start > config.start_temp:
        console.print(f"[yellow]skip[/yellow] {config.start_temp}-{actual_start - 1}C; start at {actual_start}C")
    csv_handle, writer = open_csv(config.csv_path)
    start_time = time.monotonic()
    connected = False
    heat_turned_off = False
    try:
        raise_if_cancelled(cancel_check)
        printer.connect()
        connected = True
        printer.set_nozzle(0)
        bed_target = actual_start - 1
        for target in range(actual_start, config.end_temp + 1):
            raise_if_cancelled(cancel_check)
            _announce_stage(stage_sink, console, target, config.end_temp)
            bed_target = min(config.end_temp, max(target, bed_target))
            printer.set_bed(bed_target)
            if config.final_stage.enabled and target == config.final_stage.bed_temp:
                wait_for_final_stage(
                    FinalStageSession(
                        printer=printer,
                        reader=reader,
                        console=console,
                        selected=selected,
                        config=config.final_stage,
                        stale_seconds=config.target_wait.stale_seconds,
                        debug_interval=config.debug_interval,
                        writer=writer,
                        start_time=start_time,
                        cancel_check=cancel_check,
                    )
                )
                _ = send_receiver_command(config.receiver_serial, console)
                if config.turn_off:
                    console.print("[yellow]turning printer heat off after final T-Cal stop[/yellow]")
                    printer.turn_off_heat()
                    heat_turned_off = True
                break
            bed_target = wait_for_target(
                TargetWaitSession(
                    reader=reader,
                    printer=printer,
                    console=console,
                    target_c=target,
                    selected=selected,
                    config=config.target_wait,
                    writer=writer,
                    start_time=start_time,
                    current_bed_target_c=bed_target,
                    bed_cap_c=config.end_temp,
                    cancel_check=cancel_check,
                )
            )
    finally:
        if csv_handle:
            csv_handle.close()
        if connected and config.turn_off and not heat_turned_off:
            console.print("[yellow]turning printer heat off[/yellow]")
            try:
                printer.turn_off_heat()
            finally:
                printer.close()
        else:
            printer.close()


def _announce_stage(stage_sink: CalibrationStageSink, console: Console, target_c: int, end_target_c: int) -> None:
    stage_sink(target_c, end_target_c)
    console.print(f"[bold]stage target {target_c}C[/bold]")
