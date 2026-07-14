from __future__ import annotations

import csv
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol, TextIO, override

from slimenrf_bed_cal.hid_temperature import TempSample


class CsvWriter(Protocol):
    def writerow(self, row: Iterable[str | int | float], /) -> int: ...


@dataclass(frozen=True, slots=True)
class CsvLogError(Exception):
    path: Path
    reason: str

    @override
    def __str__(self) -> str:
        return f"CSV log {self.path} failed: {self.reason}"


def open_csv(path: Path | None) -> tuple[TextIO | None, CsvWriter | None]:
    if path is None:
        return None, None
    if path.exists():
        raise CsvLogError(path, "already exists")
    if not path.parent.exists():
        raise CsvLogError(path, "parent directory does not exist")
    try:
        handle = path.open("x", newline="", encoding="utf-8")
    except FileExistsError as exc:
        raise CsvLogError(path, "already exists") from exc
    except OSError as exc:
        raise CsvLogError(path, str(exc)) from exc
    writer: CsvWriter = csv.writer(handle)
    _ = writer.writerow(["elapsed_s", "target_c", "tracker_id", "temp_c", "packet_type", "raw_temp", "rssi"])
    return handle, writer


def write_sample(writer: CsvWriter | None, elapsed_s: float, target_c: int, sample: TempSample) -> None:
    if writer is None:
        return
    _ = writer.writerow(
        [
            f"{elapsed_s:.3f}",
            target_c,
            sample.tracker_id,
            f"{sample.temp_c:.1f}",
            sample.packet_type,
            sample.raw_temp,
            sample.rssi,
        ]
    )
