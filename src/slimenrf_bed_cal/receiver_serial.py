from __future__ import annotations

import time
from dataclasses import dataclass
from typing import Final, override

from rich.console import Console
from serial import Serial, SerialException

TCAL_AUTO_OFF_COMMAND: Final = "send all tcal auto off"
ERROR_MARKERS: Final = (
    "unknown command",
    "unknown tcal",
    "invalid tcal",
    "usage: send <id|all> tcal",
)
TCAL_AUTO_OFF_SUCCESS_MARKERS: Final = (
    "t-cal auto-calibration disable request sent",
    "tcal auto-calibration disable request sent",
)


@dataclass(frozen=True, slots=True)
class ReceiverSerialSettings:
    port: str
    baud: int
    timeout_s: float
    read_seconds: float
    command: str
    dry_run: bool


@dataclass(frozen=True, slots=True)
class ReceiverSerialError(Exception):
    port: str
    reason: str

    @override
    def __str__(self) -> str:
        return f"receiver serial {self.port} failed: {self.reason}"


def send_receiver_command(settings: ReceiverSerialSettings, console: Console) -> list[str]:
    command = settings.command.strip()
    if command == "":
        raise ReceiverSerialError(settings.port, "command is empty")
    console.print(f"[blue]SERIAL[/blue] {settings.port} @ {settings.baud}: {command}")
    if settings.dry_run:
        console.print("[blue]SERIAL DRY RUN[/blue] command not sent")
        return []
    try:
        with Serial(
            settings.port,
            baudrate=settings.baud,
            timeout=settings.timeout_s,
            write_timeout=settings.timeout_s,
        ) as handle:
            handle.reset_input_buffer()
            _ = handle.write(f"{command}\n".encode())
            handle.flush()
            lines = _read_serial_lines(handle, settings.read_seconds, console)
            ensure_receiver_command_accepted(lines, command, settings.port)
            return lines
    except SerialException as exc:
        raise ReceiverSerialError(settings.port, str(exc)) from exc
    except OSError as exc:
        raise ReceiverSerialError(settings.port, str(exc)) from exc


def ensure_receiver_command_accepted(lines: list[str], command: str, port: str = "receiver console") -> None:
    for line in lines:
        lowered = line.lower()
        if any(marker in lowered for marker in ERROR_MARKERS):
            raise ReceiverSerialError(port, f"{command!r} was rejected: {line}")
    if command == TCAL_AUTO_OFF_COMMAND and not any(_is_tcal_auto_off_ack(line) for line in lines):
        raise ReceiverSerialError(port, f"{command!r} was not acknowledged by receiver console")


def _read_serial_lines(handle: Serial, read_seconds: float, console: Console) -> list[str]:
    lines: list[str] = []
    deadline = time.monotonic() + read_seconds
    while time.monotonic() < deadline:
        raw = handle.readline()
        if not raw:
            time.sleep(0.05)
            continue
        line = raw.decode("utf-8", errors="replace").rstrip()
        lines.append(line)
        console.print(f"[blue]SERIAL <=[/blue] {line}")
    if not lines:
        console.print("[blue]SERIAL[/blue] no response before read timeout")
    return lines


def _is_tcal_auto_off_ack(line: str) -> bool:
    lowered = line.lower()
    return any(marker in lowered for marker in TCAL_AUTO_OFF_SUCCESS_MARKERS)
