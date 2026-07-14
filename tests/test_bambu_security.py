from __future__ import annotations

import socket
from collections.abc import Callable

import pytest

from slimenrf_bed_cal import bambu_security
from slimenrf_bed_cal.bambu_security import BambuTargetError, validate_self_signed_bambu_target
from slimenrf_bed_cal.bambu_tls import BambuTlsIdentity

type FakeGetAddrInfoResult = list[tuple[int, int, int, str, tuple[str, int]]]


def fake_getaddrinfo_for(address: str) -> Callable[[str, int | None, int, int], FakeGetAddrInfoResult]:
    def fake_getaddrinfo(host: str, port: int | None, family: int, socket_type: int) -> FakeGetAddrInfoResult:
        _ = host
        _ = port
        _ = family
        _ = socket_type
        return [(socket.AF_INET, socket.SOCK_STREAM, 0, "", (address, 0))]

    return fake_getaddrinfo


def fake_getaddrinfo_for_addresses(*addresses: str) -> Callable[[str, int | None, int, int], FakeGetAddrInfoResult]:
    def fake_getaddrinfo(host: str, port: int | None, family: int, socket_type: int) -> FakeGetAddrInfoResult:
        _ = host
        _ = port
        _ = family
        _ = socket_type
        return [(socket.AF_INET, socket.SOCK_STREAM, 0, "", (address, 0)) for address in addresses]

    return fake_getaddrinfo


def fake_read_identity(serial: str | None, fingerprint: str = "ab" * 32) -> Callable[[str, int], BambuTlsIdentity]:
    def read_identity(host: str, port: int) -> BambuTlsIdentity:
        _ = host
        _ = port
        return BambuTlsIdentity(serial=serial, fingerprint_sha256=fingerprint)

    return read_identity


def test_validate_self_signed_bambu_target_when_private_host_and_matching_cert(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for("192.168.31.10"))
    monkeypatch.setattr(bambu_security, "read_bambu_identity_from_tls", fake_read_identity("SERIAL_ONE"))

    pinned_host = validate_self_signed_bambu_target(
        "printer.local",
        8883,
        "SERIAL_ONE",
        fingerprint_sha256=None,
    )

    assert pinned_host == "192.168.31.10"


def test_validate_self_signed_bambu_target_when_host_is_not_lan_rejects_before_cert_probe(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls: list[str] = []
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for("203.0.113.10"))

    def fake_read_identity_func(host: str, port: int) -> BambuTlsIdentity:
        calls.append(f"{host}:{port}")
        return BambuTlsIdentity(serial="SERIAL_ONE", fingerprint_sha256="ab" * 32)

    monkeypatch.setattr(bambu_security, "read_bambu_identity_from_tls", fake_read_identity_func)

    with pytest.raises(BambuTargetError, match="does not resolve"):
        validate_self_signed_bambu_target(
            "example.test",
            8883,
            "SERIAL_ONE",
            fingerprint_sha256=None,
        )

    assert calls == []


def test_validate_self_signed_bambu_target_when_cert_serial_does_not_match_rejects(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for("192.168.31.10"))
    monkeypatch.setattr(bambu_security, "read_bambu_identity_from_tls", fake_read_identity("DUMMY_CERT_SERIAL"))

    with pytest.raises(BambuTargetError, match="does not match"):
        validate_self_signed_bambu_target(
            "printer.local",
            8883,
            "DUMMY_CONFIG_SERIAL",
            fingerprint_sha256=None,
        )


def test_validate_self_signed_bambu_target_when_cert_serial_does_not_match_masks_serials(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for("192.168.31.10"))
    monkeypatch.setattr(bambu_security, "read_bambu_identity_from_tls", fake_read_identity("DUMMY_CERT_SERIAL"))

    with pytest.raises(BambuTargetError) as error:
        validate_self_signed_bambu_target(
            "printer.local",
            8883,
            "DUMMY_CONFIG_SERIAL",
            fingerprint_sha256=None,
        )

    text = str(error.value)
    assert "DUMM...RIAL" in text
    assert "DUMMY_CERT_SERIAL" not in text
    assert "DUMMY_CONFIG_SERIAL" not in text


def test_validate_self_signed_bambu_target_when_link_local_host_and_matching_cert(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for("169.254.10.20"))
    monkeypatch.setattr(bambu_security, "read_bambu_identity_from_tls", fake_read_identity("SERIAL_ONE"))

    pinned_host = validate_self_signed_bambu_target(
        "printer.local",
        8883,
        "SERIAL_ONE",
        fingerprint_sha256=None,
    )

    assert pinned_host == "169.254.10.20"


def test_validate_self_signed_bambu_target_when_host_has_mixed_lan_and_public_addresses_rejects(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for_addresses("192.168.31.10", "203.0.113.10"))

    with pytest.raises(BambuTargetError, match="also resolves to non-LAN"):
        validate_self_signed_bambu_target(
            "printer.local",
            8883,
            "SERIAL_ONE",
            fingerprint_sha256=None,
        )


def test_validate_self_signed_bambu_target_uses_pinned_lan_address_for_cert_probe(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls: list[str] = []
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for_addresses("192.168.31.10"))

    def fake_read_identity_func(host: str, port: int) -> BambuTlsIdentity:
        calls.append(f"{host}:{port}")
        return BambuTlsIdentity(serial="SERIAL_ONE", fingerprint_sha256="ab" * 32)

    monkeypatch.setattr(bambu_security, "read_bambu_identity_from_tls", fake_read_identity_func)

    pinned_host = validate_self_signed_bambu_target(
        "printer.local",
        8883,
        "SERIAL_ONE",
        fingerprint_sha256=None,
    )

    assert pinned_host == "192.168.31.10"
    assert calls == ["192.168.31.10:8883"]


def test_validate_self_signed_bambu_target_when_fingerprint_matches_allows_connection(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    fingerprint = "ab" * 32
    monkeypatch.setattr(socket, "getaddrinfo", fake_getaddrinfo_for("192.168.31.10"))
    monkeypatch.setattr(bambu_security, "read_bambu_identity_from_tls", fake_read_identity("SERIAL_ONE", fingerprint))

    pinned_host = validate_self_signed_bambu_target(
        "printer.local",
        8883,
        "SERIAL_ONE",
        fingerprint_sha256=":".join(fingerprint[index : index + 2] for index in range(0, len(fingerprint), 2)),
    )

    assert pinned_host == "192.168.31.10"
