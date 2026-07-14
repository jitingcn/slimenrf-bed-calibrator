from __future__ import annotations

import ipaddress

import pytest

from slimenrf_bed_cal import bambu_scan


def test_discover_bambu_printers_from_tls_when_network_contains_matching_host(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls: list[str] = []

    def fake_read_serial(host: str, port: int, timeout_s: float) -> str | None:
        calls.append(f"{host}:{port}:{timeout_s}")
        if host == "192.0.2.2":
            return "SERIAL_TWO"
        return None

    monkeypatch.setattr(bambu_scan, "read_bambu_serial_from_tls", fake_read_serial)
    config = bambu_scan.BambuScanConfig(
        port=8883,
        host_timeout_s=0.1,
        workers=2,
        networks=(ipaddress.IPv4Network("192.0.2.0/30"),),
    )

    printers = bambu_scan.discover_bambu_printers_from_tls(config)

    assert len(printers) == 1
    assert printers[0].source_host == "192.0.2.2"
    assert printers[0].serial == "SERIAL_TWO"
    assert set(calls) == {"192.0.2.1:8883:0.1", "192.0.2.2:8883:0.1"}


def test_discover_bambu_printers_from_tls_when_custom_network_is_too_broad_skips_scan(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls: list[str] = []

    def fake_read_serial(host: str, port: int, timeout_s: float) -> str | None:
        calls.append(f"{host}:{port}:{timeout_s}")
        return None

    monkeypatch.setattr(bambu_scan, "read_bambu_serial_from_tls", fake_read_serial)
    config = bambu_scan.BambuScanConfig(
        port=8883,
        host_timeout_s=0.1,
        workers=2,
        networks=(ipaddress.IPv4Network("192.168.0.0/16"),),
    )

    printers = bambu_scan.discover_bambu_printers_from_tls(config)

    assert printers == ()
    assert calls == []


def test_local_ipv4_networks_when_default_address_is_not_private_uses_private_hostname_address(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(bambu_scan, "_default_ipv4_address", lambda: ipaddress.IPv4Address("8.8.8.8"))
    monkeypatch.setattr(
        bambu_scan,
        "_hostname_ipv4_addresses",
        lambda: (
            ipaddress.IPv4Address("100.64.1.2"),
            ipaddress.IPv4Address("192.168.31.44"),
        ),
    )

    networks = bambu_scan.local_ipv4_networks()

    assert networks == (ipaddress.IPv4Network("192.168.31.0/24"),)


def test_local_ipv4_networks_when_only_non_lan_addresses_exist_returns_empty(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(bambu_scan, "_default_ipv4_address", lambda: ipaddress.IPv4Address("100.64.1.2"))
    monkeypatch.setattr(
        bambu_scan,
        "_hostname_ipv4_addresses",
        lambda: (
            ipaddress.IPv4Address("8.8.8.8"),
            ipaddress.IPv4Address("192.0.2.123"),
        ),
    )

    networks = bambu_scan.local_ipv4_networks()

    assert networks == ()
