from __future__ import annotations

from io import StringIO

import pytest
import typer
from rich.console import Console

from slimenrf_bed_cal import printer
from slimenrf_bed_cal.bambu_discovery import BambuDiscoveredPrinter, BambuDiscoveryError
from slimenrf_bed_cal.bambu_scan import BambuScanConfig


def test_resolve_serial_when_manual_value_is_present() -> None:
    serial = printer.resolve_serial(Console(file=StringIO()), "192.0.2.10", "  ABC123  ", 8883, dry_run=False)

    assert serial == "ABC123"


def test_resolve_serial_when_dry_run_uses_dummy() -> None:
    serial = printer.resolve_serial(Console(file=StringIO()), "127.0.0.1", None, 8883, dry_run=True)

    assert serial == printer.DUMMY_DRY_RUN_SERIAL


def test_resolve_serial_when_missing_uses_discovery(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[str] = []
    output = StringIO()

    def fake_discover(host: str, port: int) -> str:
        calls.append(f"{host}:{port}")
        return "DUMMYPRINTER001"

    monkeypatch.setattr(printer, "discover_bambu_serial", fake_discover)

    serial = printer.resolve_serial(Console(file=output), "192.0.2.10", None, 8884, dry_run=False)

    assert serial == "DUMMYPRINTER001"
    assert calls == ["192.0.2.10:8884"]
    assert "DUMM...R001" in output.getvalue()
    assert "DUMMYPRINTER001" not in output.getvalue()


def test_resolve_printer_target_when_host_missing_and_one_printer_is_found(monkeypatch: pytest.MonkeyPatch) -> None:
    def fake_udp_discover(timeout_s: float) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = timeout_s
        return ()

    def fake_tls_discover(config: BambuScanConfig | None) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = config
        return (BambuDiscoveredPrinter("SERIAL_ONE", "tls://192.0.2.10:8883", "192.0.2.10"),)

    monkeypatch.setattr(printer, "discover_bambu_printers", fake_udp_discover)
    monkeypatch.setattr(
        printer,
        "discover_bambu_printers_from_tls",
        fake_tls_discover,
    )

    target = printer.resolve_printer_target(Console(file=StringIO()), None, None, 8883, dry_run=False)

    assert target == printer.PrinterTarget(
        host="192.0.2.10",
        serial="SERIAL_ONE",
    )


def test_resolve_printer_target_when_host_missing_and_multiple_printers_are_found(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def fake_udp_discover(timeout_s: float) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = timeout_s
        return ()

    def fake_tls_discover(config: BambuScanConfig | None) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = config
        return (
            BambuDiscoveredPrinter("SERIAL_ONE", "tls://192.0.2.10:8883", "192.0.2.10"),
            BambuDiscoveredPrinter("SERIAL_TWO", "tls://192.0.2.11:8883", "192.0.2.11"),
        )

    monkeypatch.setattr(printer, "discover_bambu_printers", fake_udp_discover)
    monkeypatch.setattr(
        printer,
        "discover_bambu_printers_from_tls",
        fake_tls_discover,
    )

    with pytest.raises(BambuDiscoveryError, match="found multiple Bambu printers"):
        printer.resolve_printer_target(Console(file=StringIO()), None, None, 8883, dry_run=False)


def test_resolve_printer_target_when_host_missing_and_no_printers_are_found(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def fake_udp_discover(timeout_s: float) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = timeout_s
        return ()

    def fake_tls_discover(config: BambuScanConfig | None) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = config
        return ()

    monkeypatch.setattr(printer, "discover_bambu_printers", fake_udp_discover)
    monkeypatch.setattr(
        printer,
        "discover_bambu_printers_from_tls",
        fake_tls_discover,
    )

    with pytest.raises(BambuDiscoveryError, match="no Bambu printer found"):
        printer.resolve_printer_target(Console(file=StringIO()), None, None, 8883, dry_run=False)


def test_resolve_printer_target_when_host_missing_filters_by_manual_serial(monkeypatch: pytest.MonkeyPatch) -> None:
    def fake_udp_discover(timeout_s: float) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = timeout_s
        return ()

    def fake_tls_discover(config: BambuScanConfig | None) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = config
        return (
            BambuDiscoveredPrinter("SERIAL_ONE", "tls://192.0.2.10:8883", "192.0.2.10"),
            BambuDiscoveredPrinter("SERIAL_TWO", "tls://192.0.2.11:8883", "192.0.2.11"),
        )

    monkeypatch.setattr(printer, "discover_bambu_printers", fake_udp_discover)
    monkeypatch.setattr(
        printer,
        "discover_bambu_printers_from_tls",
        fake_tls_discover,
    )

    target = printer.resolve_printer_target(Console(file=StringIO()), None, "SERIAL_TWO", 8883, dry_run=False)

    assert target == printer.PrinterTarget(
        host="192.0.2.11",
        serial="SERIAL_TWO",
    )


def test_resolve_printer_target_when_dry_run_and_host_missing_uses_dummy() -> None:
    target = printer.resolve_printer_target(Console(file=StringIO()), None, None, 8883, dry_run=True)

    assert target == printer.PrinterTarget(
        host=printer.DUMMY_DRY_RUN_HOST,
        serial=printer.DUMMY_DRY_RUN_SERIAL,
    )


def test_resolve_printer_target_when_dry_run_and_host_missing_does_not_discover(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def fail_udp_discover(timeout_s: float) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = timeout_s
        pytest.fail("dry-run should not use UDP discovery")

    def fail_tls_discover(config: BambuScanConfig | None) -> tuple[BambuDiscoveredPrinter, ...]:
        _ = config
        pytest.fail("dry-run should not use TLS discovery")

    monkeypatch.setattr(printer, "discover_bambu_printers", fail_udp_discover)
    monkeypatch.setattr(
        printer,
        "discover_bambu_printers_from_tls",
        fail_tls_discover,
    )

    target = printer.resolve_printer_target(Console(file=StringIO()), None, "MANUAL_SERIAL", 8883, dry_run=True)

    assert target == printer.PrinterTarget(
        host=printer.DUMMY_DRY_RUN_HOST,
        serial="MANUAL_SERIAL",
    )


def test_build_printer_when_access_code_missing_does_not_discover(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[str] = []

    def fake_discover(host: str, port: int) -> str:
        calls.append(f"{host}:{port}")
        return "DISCOVERED_SERIAL"

    monkeypatch.setattr(printer, "discover_bambu_serial", fake_discover)

    with pytest.raises(typer.BadParameter, match="BAMBU_ACCESS_CODE"):
        printer.build_printer(
            Console(file=StringIO()),
            "192.0.2.10",
            None,
            None,
            8883,
            0,
            False,
            False,
            False,
            None,
        )

    assert calls == []
