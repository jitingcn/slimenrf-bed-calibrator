from __future__ import annotations  # noqa: RUF100  # noqa: SIZE_OK

from pathlib import Path

import pytest

from slimenrf_bed_cal.app_config import (
    AppConfig,
    ConfigFileError,
    ConfigSelectionError,
    PrinterCliConfig,
    load_app_config,
    merge_printer_config,
)


def test_load_app_config_when_default_file_is_missing_returns_empty(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.chdir(tmp_path)

    config = load_app_config(None)

    assert config == AppConfig()


def test_load_app_config_when_file_exists_parses_printer_settings(tmp_path: Path) -> None:
    config_path = tmp_path / "slime-bed-cal.toml"
    config_path.write_text(
        """
[printer]
host = "192.0.2.123"
serial = "DUMMY_PRINTER_SERIAL"
access_code = "DUMMY_ACCESS_CODE"
port = 8883
qos = 1
insecure_tls = true
raw_report = true
tls_fingerprint = "FILE_FINGERPRINT"
""".strip(),
        encoding="utf-8",
    )

    config = load_app_config(config_path)

    assert config.printer.host == "192.0.2.123"
    assert config.printer.serial == "DUMMY_PRINTER_SERIAL"
    assert config.printer.access_code == "DUMMY_ACCESS_CODE"
    assert config.printer.port == 8883
    assert config.printer.qos == 1
    assert config.printer.insecure_tls is True
    assert config.printer.raw_report is True
    assert config.printer.tls_fingerprint == "FILE_FINGERPRINT"


def test_load_app_config_when_file_contains_multiple_printers(tmp_path: Path) -> None:
    config_path = tmp_path / "slime-bed-cal.toml"
    config_path.write_text(
        """
[[printers]]
id = "left"
name = "Left printer"
host = "192.168.1.123"
access_code = "LEFT_ACCESS"

[[printers]]
id = "right"
name = "Right printer"
host = "192.168.1.124"
access_code = "RIGHT_ACCESS"
serial = "RIGHT_SERIAL"
""".strip(),
        encoding="utf-8",
    )

    config = load_app_config(config_path)

    assert len(config.printers) == 2
    assert config.printers[0].id == "left"
    assert config.printers[0].name == "Left printer"
    assert config.printers[1].host == "192.168.1.124"
    assert config.printers[1].serial == "RIGHT_SERIAL"


def test_load_app_config_when_explicit_file_is_missing_raises(tmp_path: Path) -> None:
    with pytest.raises(ConfigFileError, match="file does not exist"):
        load_app_config(tmp_path / "missing.toml")


def test_merge_printer_config_prefers_cli_values() -> None:
    file_config = AppConfig.model_validate(
        {
            "printer": {
                "host": "192.0.2.123",
                "serial": "FILE_SERIAL",
                "access_code": "FILE_ACCESS",
                "port": 8883,
                "qos": 0,
                "insecure_tls": True,
                "raw_report": True,
            }
        }
    )
    cli_config = PrinterCliConfig(
        host="192.0.2.124",
        serial="CLI_SERIAL",
        access_code="CLI_ACCESS",
        port=8884,
        qos=1,
        raw_report=False,
        insecure_tls=False,
        tls_fingerprint=None,
        printer_selector=None,
    )

    merged = merge_printer_config(cli_config, file_config)

    assert merged.host == "192.0.2.124"
    assert merged.serial == "CLI_SERIAL"
    assert merged.access_code == "CLI_ACCESS"
    assert merged.port == 8884
    assert merged.qos == 1
    assert merged.raw_report is False
    assert merged.insecure_tls is False


def test_merge_printer_config_uses_file_values_before_defaults() -> None:
    file_config = AppConfig.model_validate(
        {
            "printer": {
                "host": "192.0.2.123",
                "access_code": "FILE_ACCESS",
                "insecure_tls": True,
            }
        }
    )
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint=None,
        printer_selector=None,
    )

    merged = merge_printer_config(cli_config, file_config)

    assert merged.host == "192.0.2.123"
    assert merged.serial is None
    assert merged.access_code == "FILE_ACCESS"
    assert merged.port == 8883
    assert merged.qos == 0
    assert merged.raw_report is False
    assert merged.insecure_tls is True


def test_merge_printer_config_defaults_to_allowing_lan_self_signed_tls() -> None:
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint=None,
        printer_selector=None,
    )

    merged = merge_printer_config(cli_config, AppConfig())

    assert merged.insecure_tls is True


def test_merge_printer_config_when_multiple_printers_selects_by_id() -> None:
    file_config = AppConfig.model_validate(
        {
            "printers": [
                {"id": "left", "host": "192.168.1.123", "access_code": "LEFT_ACCESS"},
                {"id": "right", "host": "192.168.1.124", "access_code": "RIGHT_ACCESS", "serial": "RIGHT_SERIAL"},
            ]
        }
    )
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint=None,
        printer_selector="right",
    )

    merged = merge_printer_config(cli_config, file_config)

    assert merged.host == "192.168.1.124"
    assert merged.serial == "RIGHT_SERIAL"
    assert merged.access_code == "RIGHT_ACCESS"


def test_merge_printer_config_when_multiple_printers_selects_by_name() -> None:
    file_config = AppConfig.model_validate(
        {
            "printers": [
                {"id": "left", "name": "Left printer", "host": "192.168.1.123", "access_code": "LEFT_ACCESS"},
                {"id": "right", "name": "Right printer", "host": "192.168.1.124", "access_code": "RIGHT_ACCESS"},
            ]
        }
    )
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint=None,
        printer_selector="Left printer",
    )

    merged = merge_printer_config(cli_config, file_config)

    assert merged.host == "192.168.1.123"
    assert merged.access_code == "LEFT_ACCESS"


def test_merge_printer_config_when_multiple_printers_without_selector_raises() -> None:
    file_config = AppConfig.model_validate(
        {
            "printers": [
                {"id": "left", "host": "192.168.1.123", "access_code": "LEFT_ACCESS"},
                {"id": "right", "host": "192.168.1.124", "access_code": "RIGHT_ACCESS"},
            ]
        }
    )
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint=None,
        printer_selector=None,
    )

    with pytest.raises(ConfigSelectionError, match="multiple printers configured"):
        merge_printer_config(cli_config, file_config)


def test_merge_printer_config_when_legacy_printer_and_multiple_printers_without_selector_raises() -> None:
    file_config = AppConfig.model_validate(
        {
            "printer": {"host": "192.168.1.122", "access_code": "LEGACY_ACCESS"},
            "printers": [
                {"id": "left", "host": "192.168.1.123", "access_code": "LEFT_ACCESS"},
                {"id": "right", "host": "192.168.1.124", "access_code": "RIGHT_ACCESS"},
            ],
        }
    )
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint=None,
        printer_selector=None,
    )

    with pytest.raises(ConfigSelectionError, match="multiple printers configured"):
        merge_printer_config(cli_config, file_config)


def test_merge_printer_config_when_single_named_printer_without_selector_uses_it() -> None:
    file_config = AppConfig.model_validate(
        {"printers": [{"id": "only", "host": "192.168.1.123", "access_code": "ONLY_ACCESS"}]}
    )
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint=None,
        printer_selector=None,
    )

    merged = merge_printer_config(cli_config, file_config)

    assert merged.host == "192.168.1.123"
    assert merged.access_code == "ONLY_ACCESS"


def test_merge_printer_config_prefers_cli_tls_fingerprint() -> None:
    file_config = AppConfig.model_validate(
        {"printer": {"host": "192.168.1.123", "access_code": "FILE_ACCESS", "tls_fingerprint": "FILE_FP"}}
    )
    cli_config = PrinterCliConfig(
        host=None,
        serial=None,
        access_code=None,
        port=None,
        qos=None,
        raw_report=None,
        insecure_tls=None,
        tls_fingerprint="CLI_FP",
        printer_selector=None,
    )

    merged = merge_printer_config(cli_config, file_config)

    assert merged.tls_fingerprint == "CLI_FP"
