from __future__ import annotations

from dataclasses import dataclass

from rich.console import Console

from slimenrf_bed_cal.bambu import BambuBedClient, BambuSettings
from slimenrf_bed_cal.bambu_discovery import (
    BambuDiscoveredPrinter,
    BambuDiscoveryError,
    discover_bambu_printers,
    discover_bambu_serial,
)
from slimenrf_bed_cal.bambu_masking import mask_serial
from slimenrf_bed_cal.bambu_scan import BambuScanConfig, discover_bambu_printers_from_tls
from slimenrf_bed_cal.config import require_text

DUMMY_DRY_RUN_SERIAL = "DUMMY_PRINTER_SERIAL"
DUMMY_DRY_RUN_HOST = "127.0.0.1"


@dataclass(frozen=True, slots=True)
class PrinterTarget:
    host: str
    serial: str


def build_printer(
    console: Console,
    host: str | None,
    serial: str | None,
    access_code: str | None,
    port: int,
    qos: int,
    dry_run: bool,
    raw_report: bool,
    insecure_tls: bool,
    tls_fingerprint: str | None,
) -> BambuBedClient:
    access_code_text = require_text(access_code, "BAMBU_ACCESS_CODE / --access-code")
    target = resolve_printer_target(console, host, serial, port, dry_run)
    return BambuBedClient(
        BambuSettings(
            host=target.host,
            serial=target.serial,
            access_code=access_code_text,
            port=port,
            qos=qos,
            dry_run=dry_run,
            raw_report=raw_report,
            insecure_tls=insecure_tls,
            tls_fingerprint=tls_fingerprint,
        ),
        console,
    )


def resolve_printer_target(
    console: Console,
    host: str | None,
    serial: str | None,
    port: int,
    dry_run: bool,
) -> PrinterTarget:
    host_text = _optional_text(host)
    if host_text is not None:
        return PrinterTarget(host=host_text, serial=resolve_serial(console, host_text, serial, port, dry_run))
    if dry_run:
        return PrinterTarget(host=DUMMY_DRY_RUN_HOST, serial=_manual_serial(serial) or DUMMY_DRY_RUN_SERIAL)
    return discover_printer_target(console, serial, port)


def resolve_serial(console: Console, host: str, serial: str | None, port: int, dry_run: bool) -> str:
    manual_serial = _manual_serial(serial)
    if manual_serial is not None:
        return manual_serial
    if dry_run:
        console.print(f"[dim]Using {DUMMY_DRY_RUN_SERIAL} because --dry-run is enabled[/dim]")
        return DUMMY_DRY_RUN_SERIAL
    console.print(f"[dim]BAMBU_SERIAL not set; detecting Bambu serial from {host}[/dim]")
    resolved = discover_bambu_serial(host, port)
    console.print(f"[dim]Detected BAMBU_SERIAL={mask_serial(resolved)} for {host}[/dim]")
    return resolved


def discover_printer_target(console: Console, serial: str | None, port: int) -> PrinterTarget:
    manual_serial = _manual_serial(serial)
    console.print("[dim]BAMBU_HOST not set; discovering Bambu printers on the local network[/dim]")
    printers = _discover_candidate_printers(port)
    if manual_serial is not None:
        printers = tuple(printer for printer in printers if printer.serial == manual_serial)
    match printers:  # noqa: RUF100  # noqa: MATCH_OK
        case (printer,):
            masked_serial = mask_serial(printer.serial)
            console.print(f"[dim]Detected BAMBU_HOST={printer.source_host} BAMBU_SERIAL={masked_serial}[/dim]")
            return PrinterTarget(host=printer.source_host, serial=printer.serial)
        case ():
            detail = " matching serial" if manual_serial is not None else ""
            raise BambuDiscoveryError(
                "discover printer",
                f"no Bambu printer{detail} found; pass BAMBU_HOST / --host",
            )
        case _:
            hosts = ", ".join(sorted(printer.source_host for printer in printers))
            raise BambuDiscoveryError(
                "discover printer",
                f"found multiple Bambu printers at {hosts}; pass BAMBU_HOST / --host",
            )


def _discover_candidate_printers(port: int) -> tuple[BambuDiscoveredPrinter, ...]:
    printers: dict[str, BambuDiscoveredPrinter] = {}
    try:
        udp_printers = discover_bambu_printers(timeout_s=1.5)
    except BambuDiscoveryError:
        udp_printers = ()
    tls_printers = discover_bambu_printers_from_tls(BambuScanConfig(port=port))
    for printer in (*udp_printers, *tls_printers):
        printers[printer.serial] = printer
    return tuple(printers.values())


def _optional_text(value: str | None) -> str | None:
    if value is None or value.strip() == "":
        return None
    return value.strip()


def _manual_serial(serial: str | None) -> str | None:
    return _optional_text(serial)
