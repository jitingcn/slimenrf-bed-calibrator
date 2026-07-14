from __future__ import annotations

from pathlib import Path
from typing import Annotated

import typer
from rich.console import Console

from slimenrf_bed_cal.app_config import (
    ConfigFileError,
    ConfigSelectionError,
    PrinterCliConfig,
    PrinterRuntimeConfig,
    load_app_config,
    merge_printer_config,
)
from slimenrf_bed_cal.bambu import MAX_BED_TEMP_C, MIN_BED_TEMP_C, BambuBedClient, BambuMqttError
from slimenrf_bed_cal.bambu_discovery import BambuDiscoveryError
from slimenrf_bed_cal.config import (
    DEFAULT_ADAPTIVE_BED_LEAD_C,
    DEFAULT_ADAPTIVE_BED_STEP_C,
    DEFAULT_ADAPTIVE_MAX_RISE_C_PER_HOLD,
    DEFAULT_ADAPTIVE_RATE_WINDOW_SECONDS,
    DEFAULT_ADAPTIVE_STEP_SECONDS,
    DEFAULT_DISCOVER_SECONDS,
    DEFAULT_END_TEMP,
    DEFAULT_FINAL_HOLD_SECONDS,
    DEFAULT_FINAL_TRACKER_MIN_C,
    DEFAULT_HOLD_SECONDS,
    DEFAULT_RAMP_HOLD_SECONDS,
    DEFAULT_RAMP_STEP_SECONDS,
    DEFAULT_RECEIVER_SERIAL_PORT,
    DEFAULT_STALE_SECONDS,
    DEFAULT_START_TEMP,
    DEFAULT_TOLERANCE_C,
    CliConfigInput,
    Mode,
    RunConfig,
    build_run_config,
)
from slimenrf_bed_cal.csv_log import CsvLogError
from slimenrf_bed_cal.hid_temperature import HidOpenError, SlimeHidTempReader
from slimenrf_bed_cal.printer import build_printer
from slimenrf_bed_cal.ramp import BedRampConfig, RampConfigError
from slimenrf_bed_cal.receiver_serial import TCAL_AUTO_OFF_COMMAND, ReceiverSerialError
from slimenrf_bed_cal.runner import run_calibration, run_printer_ramp, run_printer_status, run_read_temp, run_set_bed


def main(
    mode: Annotated[Mode, typer.Option("--mode")] = Mode.CALIBRATE,
    config_file: Annotated[Path | None, typer.Option("--config", envvar="SLIME_BED_CAL_CONFIG")] = None,
    printer_selector: Annotated[
        str | None,
        typer.Option("--printer-id", "--printer-name", envvar="SLIME_BED_CAL_PRINTER_ID"),
    ] = None,
    host: Annotated[str | None, typer.Option("--host", envvar="BAMBU_HOST")] = None,
    serial: Annotated[str | None, typer.Option("--serial", envvar="BAMBU_SERIAL")] = None,
    access_code: Annotated[str | None, typer.Option("--access-code", envvar="BAMBU_ACCESS_CODE")] = None,
    port: Annotated[int | None, typer.Option("--port", envvar="BAMBU_MQTT_PORT")] = None,
    qos: Annotated[int | None, typer.Option("--qos", min=0, max=1)] = None,
    tls_fingerprint: Annotated[str | None, typer.Option("--tls-fingerprint", envvar="BAMBU_TLS_FINGERPRINT")] = None,
    set_bed_temp: Annotated[int, typer.Option("--set-bed-temp", min=MIN_BED_TEMP_C, max=MAX_BED_TEMP_C)] = (
        DEFAULT_START_TEMP
    ),
    ramp_step_seconds: Annotated[int, typer.Option("--ramp-step-seconds", min=0)] = DEFAULT_RAMP_STEP_SECONDS,
    ramp_hold_seconds: Annotated[int, typer.Option("--ramp-hold-seconds", min=0)] = DEFAULT_RAMP_HOLD_SECONDS,
    start_temp: Annotated[int, typer.Option("--start-temp", min=MIN_BED_TEMP_C, max=MAX_BED_TEMP_C)] = (
        DEFAULT_START_TEMP
    ),
    end_temp: Annotated[int, typer.Option("--end-temp", min=MIN_BED_TEMP_C, max=MAX_BED_TEMP_C)] = DEFAULT_END_TEMP,
    tolerance_c: Annotated[float, typer.Option("--tolerance-c")] = DEFAULT_TOLERANCE_C,
    hold_seconds: Annotated[int, typer.Option("--hold-seconds")] = DEFAULT_HOLD_SECONDS,
    tracker_ids: Annotated[str, typer.Option("--tracker-ids")] = "all",
    device_index: Annotated[int | None, typer.Option("--hid-device")] = None,
    hid_serial: Annotated[str | None, typer.Option("--hid-serial")] = None,
    hid_path: Annotated[str | None, typer.Option("--hid-path")] = None,
    discover_seconds: Annotated[float, typer.Option("--discover-seconds")] = DEFAULT_DISCOVER_SECONDS,
    stale_seconds: Annotated[float, typer.Option("--stale-seconds")] = DEFAULT_STALE_SECONDS,
    read_seconds: Annotated[float, typer.Option("--read-seconds")] = 10.0,
    debug_interval: Annotated[float, typer.Option("--debug-interval")] = 5.0,
    csv_path: Annotated[Path | None, typer.Option("--csv-path")] = None,
    final_tcal_auto_off: Annotated[bool, typer.Option("--final-tcal-auto-off/--no-final-tcal-auto-off")] = True,
    final_bed_temp: Annotated[int, typer.Option("--final-bed-temp", min=MIN_BED_TEMP_C, max=MAX_BED_TEMP_C)] = (
        DEFAULT_END_TEMP
    ),
    final_bed_tolerance_c: Annotated[float, typer.Option("--final-bed-tolerance-c")] = 0.0,
    final_tracker_min_c: Annotated[float, typer.Option("--final-tracker-min-c", min=0.0, max=MAX_BED_TEMP_C)] = (
        DEFAULT_FINAL_TRACKER_MIN_C
    ),
    final_hold_seconds: Annotated[int, typer.Option("--final-hold-seconds")] = DEFAULT_FINAL_HOLD_SECONDS,
    status_poll_seconds: Annotated[float, typer.Option("--status-poll-seconds")] = 2.0,
    receiver_serial_port: Annotated[str, typer.Option("--receiver-serial-port")] = DEFAULT_RECEIVER_SERIAL_PORT,
    receiver_serial_baud: Annotated[int, typer.Option("--receiver-serial-baud")] = 115200,
    receiver_serial_read_seconds: Annotated[float, typer.Option("--receiver-serial-read-seconds")] = 2.0,
    tcal_off_command: Annotated[str, typer.Option("--tcal-off-command")] = TCAL_AUTO_OFF_COMMAND,
    adaptive_bed: Annotated[bool, typer.Option("--adaptive-bed/--no-adaptive-bed")] = True,
    adaptive_bed_lead_c: Annotated[int, typer.Option("--adaptive-bed-lead-c", min=0)] = DEFAULT_ADAPTIVE_BED_LEAD_C,
    adaptive_bed_step_c: Annotated[int, typer.Option("--adaptive-bed-step-c", min=1)] = DEFAULT_ADAPTIVE_BED_STEP_C,
    adaptive_step_seconds: Annotated[float, typer.Option("--adaptive-step-seconds", min=0.0)] = (
        DEFAULT_ADAPTIVE_STEP_SECONDS
    ),
    adaptive_rate_window_seconds: Annotated[float, typer.Option("--adaptive-rate-window-seconds", min=1.0)] = (
        DEFAULT_ADAPTIVE_RATE_WINDOW_SECONDS
    ),
    adaptive_max_rise_c_per_hold: Annotated[float, typer.Option("--adaptive-max-rise-c-per-hold", min=0.0)] = (
        DEFAULT_ADAPTIVE_MAX_RISE_C_PER_HOLD
    ),
    raw_report: Annotated[bool | None, typer.Option("--raw-report/--summary-report")] = None,
    insecure_tls: Annotated[bool | None, typer.Option("--insecure-tls/--verify-tls")] = None,
    dry_run: Annotated[bool, typer.Option("--dry-run")] = False,
    turn_off: Annotated[bool, typer.Option("--turn-off/--leave-bed-on")] = True,
) -> None:
    console = Console()
    try:
        app_config = load_app_config(config_file)
        printer_config = merge_printer_config(
            PrinterCliConfig(
                printer_selector=printer_selector,
                host=host,
                serial=serial,
                access_code=access_code,
                port=port,
                qos=qos,
                raw_report=raw_report,
                insecure_tls=insecure_tls,
                tls_fingerprint=tls_fingerprint,
            ),
            app_config,
        )
        config = build_run_config(
            CliConfigInput(
                start_temp=start_temp,
                end_temp=end_temp,
                discover_seconds=discover_seconds,
                debug_interval=debug_interval,
                tracker_ids=tracker_ids,
                device_index=device_index,
                hid_serial=hid_serial,
                hid_path=hid_path,
                tolerance_c=tolerance_c,
                hold_seconds=hold_seconds,
                stale_seconds=stale_seconds,
                csv_path=csv_path,
                final_tcal_auto_off=final_tcal_auto_off,
                final_bed_temp=final_bed_temp,
                final_bed_tolerance_c=final_bed_tolerance_c,
                final_tracker_min_c=final_tracker_min_c,
                final_hold_seconds=final_hold_seconds,
                status_poll_seconds=status_poll_seconds,
                receiver_serial_port=receiver_serial_port,
                receiver_serial_baud=receiver_serial_baud,
                receiver_serial_read_seconds=receiver_serial_read_seconds,
                tcal_off_command=tcal_off_command,
                adaptive_bed=adaptive_bed,
                adaptive_bed_lead_c=adaptive_bed_lead_c,
                adaptive_bed_step_c=adaptive_bed_step_c,
                adaptive_step_seconds=adaptive_step_seconds,
                adaptive_rate_window_seconds=adaptive_rate_window_seconds,
                adaptive_max_rise_c_per_hold=adaptive_max_rise_c_per_hold,
                dry_run=dry_run,
                turn_off=turn_off,
            )
        )
        _run_mode(
            mode,
            console,
            config,
            printer_config,
            read_seconds,
            set_bed_temp,
            ramp_step_seconds,
            ramp_hold_seconds,
            dry_run,
        )
    except (
        ConfigFileError,
        ConfigSelectionError,
        BambuDiscoveryError,
        BambuMqttError,
        CsvLogError,
        HidOpenError,
        RampConfigError,
        ReceiverSerialError,
    ) as error:
        console.print(f"[red]{error}[/red]")
        raise typer.Exit(3) from error
    except KeyboardInterrupt:
        console.print("[yellow]interrupted[/yellow]")
        raise typer.Exit(130) from None


def _run_mode(
    mode: Mode,
    console: Console,
    config: RunConfig,
    printer_config: PrinterRuntimeConfig,
    read_seconds: float,
    set_bed_temp: int,
    ramp_step_seconds: int,
    ramp_hold_seconds: int,
    dry_run: bool,
) -> None:
    match mode:  # noqa: RUF100  # noqa: MATCH_OK
        case Mode.READ_TEMP:
            reader = SlimeHidTempReader.open(config.hid_selector, console)
            try:
                run_read_temp(reader, console, config, read_seconds)
            finally:
                reader.close()
        case Mode.CALIBRATE:
            printer = _build_configured_printer(console, printer_config, dry_run)
            reader = SlimeHidTempReader.open(config.hid_selector, console)
            try:
                run_calibration(printer, reader, console, config)
            finally:
                reader.close()
        case Mode.PRINTER_STATUS:
            run_printer_status(_build_configured_printer(console, printer_config, dry_run))
        case Mode.SET_BED:
            run_set_bed(
                _build_configured_printer(console, printer_config, dry_run),
                set_bed_temp,
                dry_run,
            )
        case Mode.RAMP:
            run_printer_ramp(
                _build_configured_printer(console, printer_config, dry_run),
                console,
                BedRampConfig(
                    start_temp=config.start_temp,
                    end_temp=config.end_temp,
                    step_seconds=ramp_step_seconds,
                    hold_seconds=ramp_hold_seconds,
                    dry_run=dry_run,
                ),
            )


def _build_configured_printer(
    console: Console,
    printer_config: PrinterRuntimeConfig,
    dry_run: bool,
) -> BambuBedClient:
    return build_printer(
        console,
        printer_config.host,
        printer_config.serial,
        printer_config.access_code,
        printer_config.port,
        printer_config.qos,
        dry_run,
        printer_config.raw_report,
        printer_config.insecure_tls,
        printer_config.tls_fingerprint,
    )


def run() -> None:
    typer.run(main)


if __name__ == "__main__":
    run()
