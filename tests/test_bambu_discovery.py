from __future__ import annotations

import socket
from datetime import UTC, datetime, timedelta

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.x509.oid import NameOID

from slimenrf_bed_cal.bambu_discovery import (
    BambuDiscoveryDatagram,
    find_bambu_serial,
    parse_bambu_discovery_packet,
    send_discovery_requests,
)
from slimenrf_bed_cal.bambu_tls import bambu_serial_from_tls_certificate


def test_parse_bambu_discovery_packet_when_ssdp_report_contains_serial() -> None:
    raw = (
        b"NOTIFY * HTTP/1.1\r\n"
        b"HOST: 255.255.255.255:2021\r\n"
        b"NT: urn:bambulab-com:device:3dprinter\r\n"
        b"USN: uuid:0309AA000000000::urn:bambulab-com:device:3dprinter\r\n"
        b"Location: http://192.0.2.10/description.xml\r\n"
        b"\r\n"
    )

    packet = parse_bambu_discovery_packet(raw)

    assert packet is not None
    assert packet.serial == "0309AA000000000"
    assert packet.location == "http://192.0.2.10/description.xml"


def test_parse_bambu_discovery_packet_when_search_response_uses_st_header() -> None:
    raw = (
        b"HTTP/1.1 200 OK\r\n"
        b"ST: urn:bambulab-com:device:3dprinter\r\n"
        b"USN: uuid:0309AA000000004::urn:bambulab-com:device:3dprinter\r\n"
        b"Location: http://192.0.2.12/description.xml\r\n"
        b"\r\n"
    )

    packet = parse_bambu_discovery_packet(raw)

    assert packet is not None
    assert packet.serial == "0309AA000000004"
    assert packet.location == "http://192.0.2.12/description.xml"


def test_find_bambu_serial_when_location_matches_target_ip() -> None:
    first = (
        b"NOTIFY * HTTP/1.1\r\n"
        b"NT: urn:bambulab-com:device:3dprinter\r\n"
        b"USN: uuid:0309AA000000001::urn:bambulab-com:device:3dprinter\r\n"
        b"Location: http://192.0.2.10/description.xml\r\n"
        b"\r\n"
    )
    second = (
        b"NOTIFY * HTTP/1.1\r\n"
        b"NT: urn:bambulab-com:device:3dprinter\r\n"
        b"USN: uuid:0309AA000000002::urn:bambulab-com:device:3dprinter\r\n"
        b"Location: http://192.0.2.11/description.xml\r\n"
        b"\r\n"
    )

    serial = find_bambu_serial(
        (
            BambuDiscoveryDatagram(payload=first, source_host="192.0.2.10"),
            BambuDiscoveryDatagram(payload=second, source_host="192.0.2.11"),
        ),
        "192.0.2.11",
    )

    assert serial == "0309AA000000002"


def test_bambu_serial_from_tls_certificate_when_issuer_is_bbl_ca() -> None:
    raw_cert = _self_signed_cert_der(subject_common_name="0309AA000000003", issuer_common_name="BBL CA")

    assert bambu_serial_from_tls_certificate(raw_cert) == "0309AA000000003"


def test_bambu_serial_from_tls_certificate_when_issuer_is_not_bambu() -> None:
    raw_cert = _self_signed_cert_der(subject_common_name="xiaoqiang", issuer_common_name="xiaoqiang-cn")

    assert bambu_serial_from_tls_certificate(raw_cert) is None


def test_send_discovery_requests_when_socket_is_already_listening() -> None:
    listener = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    listener.settimeout(1.0)
    listener.bind(("127.0.0.1", 0))
    local_port = listener.getsockname()[1]
    probe = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    probe.bind(("127.0.0.1", 0))
    probe_port = probe.getsockname()[1]
    try:
        send_discovery_requests((probe,), hosts=("127.0.0.1",), ports=(local_port,))

        payload, source = listener.recvfrom(4096)
    finally:
        probe.close()
        listener.close()

    assert source[1] == probe_port
    assert b"M-SEARCH * HTTP/1.1" in payload
    assert b"ST: urn:bambulab-com:device:3dprinter" in payload


def _self_signed_cert_der(subject_common_name: str, issuer_common_name: str) -> bytes:
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    now = datetime.now(UTC)
    cert = (
        x509.CertificateBuilder()
        .subject_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, subject_common_name)]))
        .issuer_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, issuer_common_name)]))
        .public_key(key.public_key())
        .serial_number(x509.random_serial_number())
        .not_valid_before(now - timedelta(days=1))
        .not_valid_after(now + timedelta(days=1))
        .sign(key, hashes.SHA256())
    )
    return cert.public_bytes(serialization.Encoding.DER)
