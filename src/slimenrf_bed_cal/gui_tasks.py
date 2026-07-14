from __future__ import annotations

import time
from collections import deque
from collections.abc import Callable
from dataclasses import dataclass
from io import StringIO
from pathlib import Path
from threading import Event, Lock, Thread
from typing import final, override

from rich.console import Console

from slimenrf_bed_cal.app_config import PrinterCliConfig, merge_printer_config
from slimenrf_bed_cal.bambu import BambuBedClient
from slimenrf_bed_cal.cancellation import RunCancelledError
from slimenrf_bed_cal.gui_config import load_gui_app_config
from slimenrf_bed_cal.gui_models import RunAction, RunSnapshot, RunStatus, StartRunRequest
from slimenrf_bed_cal.gui_simulation import SimulatedTemperatureReader
from slimenrf_bed_cal.gui_task_support import (
    build_gui_run_config,
    starting_message,
    success_message,
    user_error_message,
)
from slimenrf_bed_cal.hid_temperature import SlimeHidTempReader
from slimenrf_bed_cal.printer import build_printer
from slimenrf_bed_cal.runner import run_calibration, run_printer_status, run_read_temp

MAX_LOG_LINES = 400


@dataclass(frozen=True, slots=True)
class RunBusyError(Exception):
    @override
    def __str__(self) -> str:
        return "another hardware task is already running"


@dataclass(frozen=True, slots=True)
class RunNotActiveError(Exception):
    @override
    def __str__(self) -> str:
        return "there is no active hardware task"


@final
class _MutableRunState:
    def __init__(self) -> None:
        self.status = RunStatus.IDLE
        self.action: RunAction | None = None
        self.message = "准备就绪"
        self.started_at: float | None = None
        self.finished_at: float | None = None
        self.current_target_c: int | None = None
        self.end_target_c: int | None = None
        self.logs: deque[str] = deque(maxlen=MAX_LOG_LINES)


@final
class GuiRunManager:
    def __init__(self, config_path: Path) -> None:
        self._config_path = config_path
        self._lock = Lock()
        self._cancel_event = Event()
        self._state = _MutableRunState()
        self._thread: Thread | None = None

    def start(self, request: StartRunRequest) -> RunSnapshot:
        with self._lock:
            if self._state.status in (RunStatus.RUNNING, RunStatus.STOPPING):
                raise RunBusyError
            self._cancel_event = Event()
            self._state = _MutableRunState()
            self._state.status = RunStatus.RUNNING
            self._state.action = request.action
            self._state.message = starting_message(request.action)
            self._state.started_at = time.time()
            self._thread = Thread(target=self._execute, args=(request,), name="slime-bed-cal-task", daemon=True)
            self._thread.start()
        return self.snapshot()

    def stop(self) -> RunSnapshot:
        with self._lock:
            if self._state.status not in (RunStatus.RUNNING, RunStatus.STOPPING):
                raise RunNotActiveError
            self._state.status = RunStatus.STOPPING
            self._state.message = "正在停止并关闭热床"
            self._cancel_event.set()
        return self.snapshot()

    def snapshot(self) -> RunSnapshot:
        with self._lock:
            started_at = self._state.started_at
            finished_at = self._state.finished_at
            end_time = time.time() if finished_at is None else finished_at
            elapsed = 0.0 if started_at is None else max(0.0, end_time - started_at)
            return RunSnapshot(
                status=self._state.status,
                action=self._state.action,
                message=self._state.message,
                started_at=started_at,
                finished_at=finished_at,
                elapsed_seconds=elapsed,
                current_target_c=self._state.current_target_c,
                end_target_c=self._state.end_target_c,
                logs=tuple(self._state.logs),
            )

    def shutdown(self, timeout_s: float = 5.0) -> None:
        with self._lock:
            thread = self._thread
            active = self._state.status in (RunStatus.RUNNING, RunStatus.STOPPING)
            if active:
                self._cancel_event.set()
        if thread is not None and thread.is_alive():
            thread.join(timeout=timeout_s)

    def _execute(self, request: StartRunRequest) -> None:
        console = Console(
            file=_GuiLogWriter(self._append_log),
            color_system=None,
            force_terminal=False,
            highlight=False,
            width=120,
        )
        try:
            self._run_action(request, console)
        except RunCancelledError:
            self._append_log("已取消; 热床清理完成")
            self._finish(RunStatus.CANCELLED, "已停止, 热床已关闭")
        except Exception as exc:  # noqa: BLE001  # noqa: BROAD_EXCEPT_OK
            self._append_log(f"ERROR {type(exc).__name__}: {exc}")
            self._finish(RunStatus.FAILED, user_error_message(exc))
        else:
            self._finish(RunStatus.SUCCEEDED, success_message(request.action))

    def _run_action(self, request: StartRunRequest, console: Console) -> None:
        match request.action:  # noqa: RUF100  # noqa: MATCH_OK
            case RunAction.PRINTER_STATUS:
                run_printer_status(self._build_printer(request, console))
            case RunAction.READ_TEMP:
                config = build_gui_run_config(request)
                reader = (
                    SimulatedTemperatureReader(request.calibration.end_temp + 1.0)
                    if request.dry_run
                    else SlimeHidTempReader.open(config.hid_selector, console)
                )
                read_seconds = min(request.read_seconds, 1.0) if request.dry_run else request.read_seconds
                try:
                    run_read_temp(reader, console, config, read_seconds, self._cancel_event.is_set)
                finally:
                    reader.close()
            case RunAction.CALIBRATE:
                config = build_gui_run_config(request)
                printer = self._build_printer(request, console)
                reader = (
                    SimulatedTemperatureReader(request.calibration.end_temp + 1.0)
                    if request.dry_run
                    else SlimeHidTempReader.open(config.hid_selector, console)
                )
                try:
                    run_calibration(
                        printer,
                        reader,
                        console,
                        config,
                        self._cancel_event.is_set,
                        self._set_calibration_stage,
                    )
                finally:
                    reader.close()

    def _build_printer(self, request: StartRunRequest, console: Console) -> BambuBedClient:
        printer_config = merge_printer_config(
            PrinterCliConfig(
                printer_selector=request.printer_selector,
                host=None,
                serial=None,
                access_code=None,
                port=None,
                qos=None,
                raw_report=None,
                insecure_tls=None,
                tls_fingerprint=None,
            ),
            load_gui_app_config(self._config_path),
        )
        return build_printer(
            console,
            printer_config.host,
            printer_config.serial,
            printer_config.access_code,
            printer_config.port,
            printer_config.qos,
            request.dry_run,
            printer_config.raw_report,
            printer_config.insecure_tls,
            printer_config.tls_fingerprint,
        )

    def _append_log(self, line: str) -> None:
        text = line.strip()
        if not text:
            return
        with self._lock:
            self._state.logs.append(text)

    def _set_calibration_stage(self, target_c: int, end_target_c: int) -> None:
        with self._lock:
            self._state.current_target_c = target_c
            self._state.end_target_c = end_target_c
            self._state.message = f"正在校准 {target_c}C / {end_target_c}C"

    def _finish(self, status: RunStatus, message: str) -> None:
        with self._lock:
            self._state.status = status
            self._state.message = message
            self._state.finished_at = time.time()


@final
class _GuiLogWriter(StringIO):
    def __init__(self, append_line: Callable[[str], None]) -> None:
        super().__init__()
        self.name = "<gui-log>"
        self._append_line = append_line
        self._partial = ""

    @override
    def writable(self) -> bool:
        return True

    @override
    def write(self, text: str) -> int:
        normalized = text.replace("\r\n", "\n").replace("\r", "\n")
        parts = (self._partial + normalized).split("\n")
        self._partial = parts.pop()
        for line in parts:
            self._append_line(line)
        return len(text)

    @override
    def flush(self) -> None:
        if self._partial:
            self._append_line(self._partial)
            self._partial = ""
