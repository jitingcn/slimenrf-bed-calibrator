from __future__ import annotations

import time
from dataclasses import replace
from io import StringIO
from typing import Never, final, override

import pytest
from rich.console import Console

from slimenrf_bed_cal.bambu import BambuBedClient, BambuSettings
from slimenrf_bed_cal.calibration import AdaptiveBedConfig, TargetWaitConfig, TargetWaitSession, wait_for_target
from slimenrf_bed_cal.cancellation import RunCancelledError, raise_if_cancelled
from slimenrf_bed_cal.config import build_run_config, default_cli_config_input
from slimenrf_bed_cal.hid_temperature import TempSample
from slimenrf_bed_cal.runner import run_calibration


class UnusedReader:
    def read_samples(self, timeout_ms: int = 500) -> Never:
        raise AssertionError(f"reader should not be called, timeout={timeout_ms}")


class UnusedPrinter:
    def set_bed(self, temp_c: int) -> None:
        raise AssertionError(f"printer should not be called, target={temp_c}")


@final
class RepeatingReader:
    def read_samples(self, timeout_ms: int = 500) -> list[TempSample]:
        _ = timeout_ms
        return [
            TempSample(
                tracker_id=1,
                temp_c=25.0,
                packet_type=0,
                rssi=200,
                raw_temp=100,
                received_at=time.monotonic(),
            )
        ]


@final
class RecordingBambuClient(BambuBedClient):
    connected_for_test: bool
    heat_turned_off: bool
    closed_for_test: bool

    def __init__(self, console: Console) -> None:
        super().__init__(
            BambuSettings(host="127.0.0.1", serial="DUMMY_SERIAL", access_code="DUMMY_CODE", dry_run=True),
            console,
        )
        self.connected_for_test = False
        self.heat_turned_off = False
        self.closed_for_test = False

    @override
    def connect(self) -> None:
        self.connected_for_test = True
        super().connect()

    @override
    def turn_off_heat(self) -> None:
        self.heat_turned_off = True
        super().turn_off_heat()

    @override
    def close(self) -> None:
        self.closed_for_test = True
        super().close()


def test_raise_if_cancelled_when_requested_raises_typed_error() -> None:
    with pytest.raises(RunCancelledError, match="operation cancelled"):
        raise_if_cancelled(lambda: True)


def test_wait_for_target_checks_cancellation_before_hardware_read() -> None:
    session = TargetWaitSession(
        reader=UnusedReader(),
        printer=UnusedPrinter(),
        console=Console(file=StringIO()),
        target_c=30,
        selected=frozenset({1}),
        config=TargetWaitConfig(
            tolerance_c=1.0,
            hold_seconds=5,
            stale_seconds=5.0,
            debug_interval=1.0,
            adaptive_bed=AdaptiveBedConfig(
                enabled=False,
                max_lead_c=0,
                step_c=1,
                step_seconds=60.0,
                rate_window_seconds=60.0,
                max_rise_c_per_second=0.0,
            ),
        ),
        writer=None,
        start_time=0.0,
        current_bed_target_c=30,
        bed_cap_c=45,
        cancel_check=lambda: True,
    )

    with pytest.raises(RunCancelledError):
        wait_for_target(session)


def test_run_calibration_when_cancelled_after_connect_turns_off_heat_and_closes() -> None:
    output = StringIO()
    console = Console(file=output)
    printer = RecordingBambuClient(console)
    config = build_run_config(
        replace(
            default_cli_config_input(),
            discover_seconds=0.001,
            final_tcal_auto_off=False,
            csv_path=None,
            dry_run=True,
            turn_off=True,
        )
    )

    with pytest.raises(RunCancelledError):
        run_calibration(printer, RepeatingReader(), console, config, lambda: printer.connected_for_test)

    assert printer.heat_turned_off
    assert printer.closed_for_test
    assert "turning printer heat off" in output.getvalue()
