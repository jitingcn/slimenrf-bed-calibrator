from __future__ import annotations

from pathlib import Path

from slimenrf_bed_cal.app_config import (
    AppConfig,
    ConfigSelectionError,
    PrinterFileConfig,
    configured_printers,
    load_app_config,
)
from slimenrf_bed_cal.app_config_store import remove_printer, save_app_config, upsert_printer
from slimenrf_bed_cal.bambu import DEFAULT_PORT
from slimenrf_bed_cal.gui_models import PrinterSaveRequest, PrinterView


def load_printer_views(path: Path) -> tuple[PrinterView, ...]:
    printers = configured_printers(load_gui_app_config(path))
    return tuple(_printer_view(printer, index) for index, printer in enumerate(printers))


def save_printer_request(path: Path, request: PrinterSaveRequest) -> tuple[PrinterView, ...]:
    config = load_gui_app_config(path)
    existing = _find_existing(config, request.existing_selector)
    secret = None if request.access_code is None else request.access_code.get_secret_value().strip()
    printer = PrinterFileConfig(
        id=request.id,
        name=request.name,
        host=request.host,
        serial=None if existing is None else existing.serial,
        access_code=secret or (None if existing is None else existing.access_code),
        port=request.port,
        qos=None if existing is None else existing.qos,
        raw_report=None if existing is None else existing.raw_report,
        insecure_tls=not request.verify_tls,
        tls_fingerprint=request.tls_fingerprint,
    )
    updated = upsert_printer(config, printer, existing_selector=request.existing_selector)
    save_app_config(path, updated)
    return tuple(_printer_view(item, index) for index, item in enumerate(configured_printers(updated)))


def delete_printer_request(path: Path, selector: str) -> tuple[PrinterView, ...]:
    updated = remove_printer(load_gui_app_config(path), selector)
    save_app_config(path, updated)
    return tuple(_printer_view(item, index) for index, item in enumerate(configured_printers(updated)))


def load_gui_app_config(path: Path) -> AppConfig:
    if not path.exists():
        return AppConfig()
    return load_app_config(path)


def _find_existing(config: AppConfig, selector: str | None) -> PrinterFileConfig | None:
    if selector is None:
        return None
    matches = tuple(printer for printer in configured_printers(config) if selector in _selectors(printer))
    match matches:  # noqa: RUF100  # noqa: MATCH_OK
        case (printer,):
            return printer
        case ():
            raise ConfigSelectionError(f"printer {selector!r} was not found")
        case _:
            raise ConfigSelectionError(f"printer selector {selector!r} matches multiple configured printers")


def _printer_view(printer: PrinterFileConfig, index: int) -> PrinterView:
    selector = printer.id or printer.name or f"printer-{index + 1}"
    return PrinterView(
        selector=selector,
        id=printer.id,
        name=printer.name,
        host=printer.host,
        port=printer.port or DEFAULT_PORT,
        has_access_code=bool(printer.access_code),
        verify_tls=printer.insecure_tls is False,
        tls_fingerprint=printer.tls_fingerprint,
    )


def _selectors(printer: PrinterFileConfig) -> tuple[str, ...]:
    return tuple(value.strip() for value in (printer.id, printer.name) if value is not None and value.strip())
