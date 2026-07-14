from __future__ import annotations

import tomllib
from dataclasses import dataclass
from pathlib import Path
from typing import ClassVar, Final, override

from pydantic import BaseModel, ConfigDict, Field, ValidationError

from slimenrf_bed_cal.bambu import DEFAULT_PORT

DEFAULT_CONFIG_PATH: Final = Path("slime-bed-cal.toml")


class PrinterFileConfig(BaseModel):
    model_config: ClassVar[ConfigDict] = ConfigDict(frozen=True, extra="forbid", str_strip_whitespace=True)

    id: str | None = None
    name: str | None = None
    host: str | None = None
    serial: str | None = None
    access_code: str | None = None
    port: int | None = Field(default=None, ge=1, le=65535)
    qos: int | None = Field(default=None, ge=0, le=1)
    raw_report: bool | None = None
    insecure_tls: bool | None = None
    tls_fingerprint: str | None = None


class AppConfig(BaseModel):
    model_config: ClassVar[ConfigDict] = ConfigDict(frozen=True, extra="forbid")

    printer: PrinterFileConfig = Field(default_factory=PrinterFileConfig)
    printers: tuple[PrinterFileConfig, ...] = ()


@dataclass(frozen=True, slots=True)
class ConfigFileError(Exception):
    path: Path
    reason: str

    @override
    def __str__(self) -> str:
        return f"config {self.path} failed: {self.reason}"


@dataclass(frozen=True, slots=True)
class ConfigSelectionError(Exception):
    reason: str

    @override
    def __str__(self) -> str:
        return f"printer config failed: {self.reason}"


@dataclass(frozen=True, slots=True)
class PrinterCliConfig:
    printer_selector: str | None
    host: str | None
    serial: str | None
    access_code: str | None
    port: int | None
    qos: int | None
    raw_report: bool | None
    insecure_tls: bool | None
    tls_fingerprint: str | None


@dataclass(frozen=True, slots=True)
class PrinterRuntimeConfig:
    host: str | None
    serial: str | None
    access_code: str | None
    port: int
    qos: int
    raw_report: bool
    insecure_tls: bool
    tls_fingerprint: str | None


def load_app_config(config_path: Path | None) -> AppConfig:
    path = config_path or DEFAULT_CONFIG_PATH
    if not path.exists():
        if config_path is None:
            return AppConfig()
        raise ConfigFileError(path, "file does not exist")
    try:
        with path.open("rb") as config_file:
            raw_data = tomllib.load(config_file)
    except OSError as exc:
        raise ConfigFileError(path, str(exc)) from exc
    except tomllib.TOMLDecodeError as exc:
        raise ConfigFileError(path, str(exc)) from exc
    try:
        return AppConfig.model_validate(raw_data)
    except ValidationError as exc:
        raise ConfigFileError(path, "configuration values do not match the expected schema") from exc


def merge_printer_config(cli: PrinterCliConfig, config: AppConfig) -> PrinterRuntimeConfig:
    printer = _select_file_printer(cli, config)
    return PrinterRuntimeConfig(
        host=_pick_text(cli.host, printer.host),
        serial=_pick_text(cli.serial, printer.serial),
        access_code=_pick_text(cli.access_code, printer.access_code),
        port=_pick_value(cli.port, printer.port, DEFAULT_PORT),
        qos=_pick_value(cli.qos, printer.qos, 0),
        raw_report=_pick_value(cli.raw_report, printer.raw_report, False),
        insecure_tls=_pick_value(cli.insecure_tls, printer.insecure_tls, True),
        tls_fingerprint=_pick_text(cli.tls_fingerprint, printer.tls_fingerprint),
    )


def _select_file_printer(cli: PrinterCliConfig, config: AppConfig) -> PrinterFileConfig:
    selector = _optional_text(cli.printer_selector)
    if selector is not None:
        return _match_selected_printer(selector, config)
    match config.printers:  # noqa: RUF100  # noqa: MATCH_OK
        case ():
            return config.printer
        case (printer,):
            return printer
        case _:
            choices = ", ".join(printer_label(printer) for printer in config.printers)
            raise ConfigSelectionError(f"multiple printers configured ({choices}); pass --printer-id or --printer-name")


def _match_selected_printer(selector: str, config: AppConfig) -> PrinterFileConfig:
    candidates = tuple(printer for printer in configured_printers(config) if selector in _printer_selectors(printer))
    match candidates:  # noqa: RUF100  # noqa: MATCH_OK
        case (printer,):
            return printer
        case ():
            choices = ", ".join(printer_label(printer) for printer in configured_printers(config))
            raise ConfigSelectionError(f"printer {selector!r} was not found; available printers: {choices or 'none'}")
        case _:
            raise ConfigSelectionError(f"printer selector {selector!r} matches multiple configured printers")


def configured_printers(config: AppConfig) -> tuple[PrinterFileConfig, ...]:
    if _has_printer_values(config.printer) or _printer_selectors(config.printer):
        return (config.printer, *config.printers)
    return config.printers


def _has_printer_values(printer: PrinterFileConfig) -> bool:
    values = (
        printer.host,
        printer.serial,
        printer.access_code,
        printer.port,
        printer.qos,
        printer.raw_report,
        printer.insecure_tls,
        printer.tls_fingerprint,
    )
    return any(value is not None for value in values)


def _printer_selectors(printer: PrinterFileConfig) -> tuple[str, ...]:
    return tuple(value for value in (_optional_text(printer.id), _optional_text(printer.name)) if value is not None)


def printer_label(printer: PrinterFileConfig) -> str:
    selectors = _printer_selectors(printer)
    if selectors:
        return "/".join(selectors)
    return "<unnamed>"


def _pick_text(cli_value: str | None, file_value: str | None) -> str | None:
    if cli_value is not None and cli_value.strip() != "":
        return cli_value
    return file_value


def _optional_text(value: str | None) -> str | None:
    if value is None or value.strip() == "":
        return None
    return value.strip()


def _pick_value[T](cli_value: T | None, file_value: T | None, default: T) -> T:
    if cli_value is not None:
        return cli_value
    if file_value is not None:
        return file_value
    return default
