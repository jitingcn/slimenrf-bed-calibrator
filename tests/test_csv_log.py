from __future__ import annotations

from pathlib import Path

import pytest

from slimenrf_bed_cal.csv_log import CsvLogError, open_csv


def test_open_csv_when_path_exists(tmp_path: Path) -> None:
    path = tmp_path / "temp_cal.csv"
    path.write_text("existing", encoding="utf-8")

    with pytest.raises(CsvLogError, match="already exists"):
        open_csv(path)


def test_open_csv_when_parent_is_missing(tmp_path: Path) -> None:
    path = tmp_path / "missing" / "temp_cal.csv"

    with pytest.raises(CsvLogError, match="parent directory does not exist"):
        open_csv(path)
