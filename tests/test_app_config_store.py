from __future__ import annotations

import stat
from pathlib import Path

import pytest

from slimenrf_bed_cal.app_config import AppConfig, ConfigSelectionError, PrinterFileConfig, load_app_config
from slimenrf_bed_cal.app_config_store import save_app_config, upsert_printer


def test_save_app_config_writes_multi_printer_config_with_private_mode(tmp_path: Path) -> None:
    path = tmp_path / "slime-bed-cal.toml"
    config = AppConfig(
        printers=(
            PrinterFileConfig(id="left-bed", name="Left Bambu", access_code="DUMMY_CODE"),
            PrinterFileConfig(id="right-bed", name="Right Bambu", host="192.168.1.124"),
        )
    )

    save_app_config(path, config)

    loaded = load_app_config(path)
    assert loaded == config
    assert stat.S_IMODE(path.stat().st_mode) == 0o600


def test_upsert_printer_rejects_duplicate_name() -> None:
    config = AppConfig(printers=(PrinterFileConfig(id="left-bed", name="Printer"),))

    with pytest.raises(ConfigSelectionError, match="already configured"):
        upsert_printer(config, PrinterFileConfig(id="right-bed", name="Printer"))


def test_upsert_printer_replaces_legacy_entry_and_preserves_other_devices() -> None:
    config = AppConfig(
        printer=PrinterFileConfig(id="left-bed", name="Left"),
        printers=(PrinterFileConfig(id="right-bed", name="Right"),),
    )

    updated = upsert_printer(
        config,
        PrinterFileConfig(id="left-bed", name="Left Updated", host="192.168.1.123"),
        existing_selector="left-bed",
    )

    assert updated.printer == PrinterFileConfig()
    assert updated.printers == (
        PrinterFileConfig(id="left-bed", name="Left Updated", host="192.168.1.123"),
        PrinterFileConfig(id="right-bed", name="Right"),
    )
