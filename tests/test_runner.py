from __future__ import annotations

import pytest

from slimenrf_bed_cal.runner import run_set_bed


class PublishFailureError(RuntimeError):
    pass


class FailingPrinter:
    def __init__(self, fail_nozzle: bool) -> None:
        self.fail_nozzle: bool = fail_nozzle
        self.calls: list[str] = []
        self.closed: bool = False

    def connect(self) -> None:
        self.calls.append("connect")

    def set_nozzle(self, temp_c: int) -> None:
        self.calls.append(f"nozzle:{temp_c}")
        if self.fail_nozzle:
            raise PublishFailureError("nozzle publish failed")

    def set_bed(self, temp_c: int) -> None:
        self.calls.append(f"bed:{temp_c}")

    def request_status(self) -> None:
        self.calls.append("status")

    def close(self) -> None:
        self.closed = True
        self.calls.append("close")


class SleepRecorder:
    def __init__(self) -> None:
        self.seconds: list[float] = []

    def sleep(self, seconds: float) -> None:
        self.seconds.append(seconds)


def test_run_set_bed_when_nozzle_publish_fails_still_closes() -> None:
    printer = FailingPrinter(fail_nozzle=True)

    with pytest.raises(RuntimeError, match="nozzle publish failed"):
        run_set_bed(printer, 41)

    assert printer.calls == ["connect", "nozzle:0", "close"]
    assert printer.closed


def test_run_set_bed_when_live_waits_before_status_poll() -> None:
    printer = FailingPrinter(fail_nozzle=False)
    sleeper = SleepRecorder()

    run_set_bed(printer, 41, dry_run=False, sleeper=sleeper.sleep)

    assert printer.calls == ["connect", "nozzle:0", "bed:41", "status", "close"]
    assert sleeper.seconds == [2.0]


def test_run_set_bed_when_dry_run_skips_settle_wait() -> None:
    printer = FailingPrinter(fail_nozzle=False)
    sleeper = SleepRecorder()

    run_set_bed(printer, 41, dry_run=True, sleeper=sleeper.sleep)

    assert printer.calls == ["connect", "nozzle:0", "bed:41", "status", "close"]
    assert sleeper.seconds == []
