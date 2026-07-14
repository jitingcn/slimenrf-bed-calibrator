from __future__ import annotations

import time
from collections import deque
from dataclasses import dataclass
from typing import Protocol

from rich.console import Console
from rich.table import Table

from slimenrf_bed_cal.cancellation import CancelCheck, never_cancelled, raise_if_cancelled
from slimenrf_bed_cal.csv_log import CsvWriter, write_sample
from slimenrf_bed_cal.hid_temperature import TemperatureReader, TempSample


class BedTargetController(Protocol):
    def set_bed(self, temp_c: int) -> None: ...


@dataclass(frozen=True, slots=True)
class AdaptiveBedConfig:
    enabled: bool
    max_lead_c: int
    step_c: int
    step_seconds: float
    rate_window_seconds: float
    max_rise_c_per_second: float


@dataclass(frozen=True, slots=True)
class TargetWaitConfig:
    tolerance_c: float
    hold_seconds: int
    stale_seconds: float
    debug_interval: float
    adaptive_bed: AdaptiveBedConfig


@dataclass(frozen=True, slots=True)
class ReadinessCheck:
    target_c: float
    selected: frozenset[int]
    tolerance_c: float
    stale_seconds: float


@dataclass(frozen=True, slots=True)
class AdaptiveBedState:
    target_c: int
    current_bed_target_c: int
    tracker_rise_c_per_second: float
    seconds_since_step: float
    target_ready: bool
    bed_cap_c: int | None


@dataclass(frozen=True, slots=True)
class TargetWaitSession:
    reader: TemperatureReader
    printer: BedTargetController
    console: Console
    target_c: int
    selected: frozenset[int]
    config: TargetWaitConfig
    writer: CsvWriter | None
    start_time: float
    current_bed_target_c: int
    bed_cap_c: int
    cancel_check: CancelCheck = never_cancelled


def print_temp_table(console: Console, temps: dict[int, TempSample]) -> None:
    table = Table(title="Latest tracker temperatures")
    table.add_column("Tracker", justify="right")
    table.add_column("Temp C", justify="right")
    table.add_column("Packet", justify="right")
    table.add_column("RSSI", justify="right")
    for tracker_id in sorted(temps):
        sample = temps[tracker_id]
        table.add_row(str(tracker_id), f"{sample.temp_c:.1f}", str(sample.packet_type), str(sample.rssi))
    console.print(table)


def read_for_seconds(
    reader: TemperatureReader,
    console: Console,
    seconds: float,
    tracker_ids: frozenset[int] | None,
    debug_interval: float,
    cancel_check: CancelCheck = never_cancelled,
) -> dict[int, TempSample]:
    temps: dict[int, TempSample] = {}
    start = time.monotonic()
    last_log = 0.0
    while time.monotonic() - start < seconds:
        raise_if_cancelled(cancel_check)
        for sample in reader.read_samples(timeout_ms=500):
            if tracker_ids is not None and sample.tracker_id not in tracker_ids:
                continue
            temps[sample.tracker_id] = sample
        now = time.monotonic()
        if now - last_log >= debug_interval and temps:
            print_temp_table(console, temps)
            last_log = now
    return temps


def ready_trackers(
    check: ReadinessCheck,
    temps: dict[int, TempSample],
    now: float | None = None,
) -> tuple[list[int], list[tuple[int, float]]]:
    checked_at = time.monotonic() if now is None else now
    missing = [
        tracker_id
        for tracker_id in check.selected
        if tracker_id not in temps or checked_at - temps[tracker_id].received_at > check.stale_seconds
    ]
    cold = [
        (tracker_id, temps[tracker_id].temp_c)
        for tracker_id in check.selected
        if tracker_id not in missing and temps[tracker_id].temp_c < check.target_c - check.tolerance_c
    ]
    return sorted(missing), cold


def next_adaptive_bed_target(state: AdaptiveBedState, config: AdaptiveBedConfig) -> int:
    max_by_lead = state.target_c + config.max_lead_c
    max_target = max_by_lead if state.bed_cap_c is None else min(max_by_lead, state.bed_cap_c)
    if (
        not config.enabled
        or state.target_ready
        or state.current_bed_target_c >= max_target
        or state.seconds_since_step < config.step_seconds
        or state.tracker_rise_c_per_second > config.max_rise_c_per_second
    ):
        return state.current_bed_target_c
    return min(max_target, state.current_bed_target_c + config.step_c)


def wait_for_target(session: TargetWaitSession) -> int:
    temps: dict[int, TempSample] = {}
    stable_since: float | None = None
    rate_samples: deque[tuple[float, float]] = deque()
    last_log = 0.0
    last_adaptive_step = time.monotonic()
    current_bed_target_c = session.current_bed_target_c
    while True:
        raise_if_cancelled(session.cancel_check)
        for sample in session.reader.read_samples(timeout_ms=500):
            if sample.tracker_id not in session.selected:
                continue
            temps[sample.tracker_id] = sample
            write_sample(session.writer, time.monotonic() - session.start_time, session.target_c, sample)
        readiness = ReadinessCheck(
            target_c=session.target_c,
            selected=session.selected,
            tolerance_c=session.config.tolerance_c,
            stale_seconds=session.config.stale_seconds,
        )
        missing, cold = ready_trackers(readiness, temps)
        now = time.monotonic()
        if missing or cold:
            stable_since = None
        elif stable_since is None:
            stable_since = now
            session.console.print(
                f"[green]target {session.target_c}C reached[/green]; holding {session.config.hold_seconds}s"
            )
        hold_elapsed = 0.0 if stable_since is None else now - stable_since
        target_ready = stable_since is not None
        if not missing:
            _record_rate_sample(
                rate_samples,
                now,
                _selected_average_temp(session.selected, temps),
                session.config.adaptive_bed.rate_window_seconds,
            )
        rate = _rise_rate(rate_samples)
        if rate is not None:
            adaptive_state = AdaptiveBedState(
                target_c=session.target_c,
                current_bed_target_c=current_bed_target_c,
                tracker_rise_c_per_second=rate,
                seconds_since_step=now - last_adaptive_step,
                target_ready=target_ready,
                bed_cap_c=session.bed_cap_c,
            )
            next_bed_target = next_adaptive_bed_target(adaptive_state, session.config.adaptive_bed)
            if next_bed_target != current_bed_target_c:
                current_bed_target_c = next_bed_target
                last_adaptive_step = now
                session.printer.set_bed(current_bed_target_c)
                message = (
                    f"[blue]adaptive bed lead[/blue] target={session.target_c}C bed={current_bed_target_c}C "
                    f"tracker_rate={rate * 60.0:.3f}C/min"
                )
                session.console.print(message)
        if now - last_log >= session.config.debug_interval:
            _print_target_status(
                session.console,
                session.target_c,
                current_bed_target_c,
                hold_elapsed,
                temps,
                missing,
                cold,
                rate,
            )
            last_log = now
        if stable_since is not None and hold_elapsed >= session.config.hold_seconds:
            return current_bed_target_c


def _selected_average_temp(selected: frozenset[int], temps: dict[int, TempSample]) -> float:
    return sum(temps[tracker_id].temp_c for tracker_id in selected) / len(selected)


def _rise_rate(samples: deque[tuple[float, float]]) -> float | None:
    if len(samples) < 2:
        return None
    first_time, first_temp = samples[0]
    last_time, last_temp = samples[-1]
    elapsed = last_time - first_time
    if elapsed <= 0.0:
        return None
    return (last_temp - first_temp) / elapsed


def _record_rate_sample(
    samples: deque[tuple[float, float]],
    now: float,
    avg_temp_c: float,
    window_seconds: float,
) -> None:
    samples.append((now, avg_temp_c))
    while samples and now - samples[0][0] > window_seconds:
        _ = samples.popleft()


def _print_target_status(
    console: Console,
    target_c: int,
    bed_target_c: int,
    hold_elapsed: float,
    temps: dict[int, TempSample],
    missing: list[int],
    cold: list[tuple[int, float]],
    rate: float | None,
) -> None:
    temp_text = ", ".join(f"{tid}:{temps[tid].temp_c:.1f}C" for tid in sorted(temps))
    cold_text = ", ".join(f"{tid}:{temp:.1f}C" for tid, temp in cold)
    rate_text = "-" if rate is None else f"{rate * 60.0:.3f}C/min"
    message = (
        f"[yellow]target={target_c}C[/yellow] bed={bed_target_c}C rate={rate_text} "
        f"hold={hold_elapsed:.0f}s missing={missing or '-'} cold={cold_text or '-'} temps={temp_text or '-'}"
    )
    console.print(message)
