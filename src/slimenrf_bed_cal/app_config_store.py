from __future__ import annotations

import os
import tempfile
from pathlib import Path
from typing import Final

import tomli_w

from slimenrf_bed_cal.app_config import (
    AppConfig,
    ConfigFileError,
    ConfigSelectionError,
    PrinterFileConfig,
    configured_printers,
)

CONFIG_FILE_MODE: Final = 0o600


def upsert_printer(
    config: AppConfig,
    printer: PrinterFileConfig,
    *,
    existing_selector: str | None = None,
) -> AppConfig:
    _require_selector(printer)
    printers = list(configured_printers(config))
    if existing_selector is None:
        printers.append(printer)
    else:
        matching_indices = [
            index for index, candidate in enumerate(printers) if existing_selector in _selectors(candidate)
        ]
        match matching_indices:  # noqa: RUF100  # noqa: MATCH_OK
            case [index]:
                printers[index] = printer
            case []:
                raise ConfigSelectionError(f"printer {existing_selector!r} was not found")
            case _:
                reason = f"printer selector {existing_selector!r} matches multiple configured printers"
                raise ConfigSelectionError(reason)
    _ensure_unique_selectors(printers)
    return AppConfig(printers=tuple(printers))


def remove_printer(config: AppConfig, selector: str) -> AppConfig:
    printers = list(configured_printers(config))
    remaining = [printer for printer in printers if selector not in _selectors(printer)]
    if len(remaining) == len(printers):
        raise ConfigSelectionError(f"printer {selector!r} was not found")
    if len(remaining) < len(printers) - 1:
        raise ConfigSelectionError(f"printer selector {selector!r} matches multiple configured printers")
    return AppConfig(printers=tuple(remaining))


def save_app_config(path: Path, config: AppConfig) -> None:
    payload = config.model_dump(mode="python", exclude_none=True)
    if payload.get("printer") == {}:
        _ = payload.pop("printer")
    if payload.get("printers") == ():
        _ = payload.pop("printers")
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary_path: Path | None = None
    try:
        descriptor, temporary_name = tempfile.mkstemp(prefix=f".{path.name}.", suffix=".tmp", dir=path.parent)
        temporary_path = Path(temporary_name)
        with os.fdopen(descriptor, "wb") as config_file:
            tomli_w.dump(payload, config_file)
            config_file.flush()
            os.fsync(config_file.fileno())
        temporary_path.replace(path)
        path.chmod(CONFIG_FILE_MODE)
    except (OSError, TypeError) as exc:
        raise ConfigFileError(path, str(exc)) from exc
    finally:
        if temporary_path is not None:
            temporary_path.unlink(missing_ok=True)


def _require_selector(printer: PrinterFileConfig) -> None:
    if not _selectors(printer):
        raise ConfigSelectionError("a printer id or name is required")


def _ensure_unique_selectors(printers: list[PrinterFileConfig]) -> None:
    seen: set[str] = set()
    for printer in printers:
        for selector in _selectors(printer):
            if selector in seen:
                raise ConfigSelectionError(f"printer selector {selector!r} is already configured")
            seen.add(selector)


def _selectors(printer: PrinterFileConfig) -> tuple[str, ...]:
    return tuple(value.strip() for value in (printer.id, printer.name) if value is not None and value.strip())
