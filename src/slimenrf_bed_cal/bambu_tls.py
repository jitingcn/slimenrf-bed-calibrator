from __future__ import annotations

import socket
import ssl
from dataclasses import dataclass
from hashlib import sha256
from typing import Final, override

from cryptography import x509
from cryptography.x509.oid import NameOID, ObjectIdentifier

BAMBU_TLS_ISSUER_ORG: Final = "BBL Technologies Co., Ltd"
DEFAULT_TLS_PORT: Final = 8883


@dataclass(frozen=True, slots=True)
class BambuTlsError(Exception):
    reason: str

    @override
    def __str__(self) -> str:
        return self.reason


@dataclass(frozen=True, slots=True)
class BambuTlsIdentity:
    serial: str | None
    fingerprint_sha256: str


def read_bambu_serial_from_tls(host: str, port: int = DEFAULT_TLS_PORT, timeout_s: float = 5.0) -> str | None:
    return read_bambu_identity_from_tls(host, port, timeout_s).serial


def read_bambu_identity_from_tls(host: str, port: int = DEFAULT_TLS_PORT, timeout_s: float = 5.0) -> BambuTlsIdentity:
    try:
        raw_cert = _read_tls_certificate(host, port, timeout_s)
    except (OSError, ssl.SSLError) as exc:
        raise BambuTlsError(f"TLS certificate probe failed on {host}:{port}: {exc}") from exc
    return BambuTlsIdentity(
        serial=bambu_serial_from_tls_certificate(raw_cert),
        fingerprint_sha256=sha256(raw_cert).hexdigest(),
    )


def bambu_serial_from_tls_certificate(raw_cert: bytes) -> str | None:
    cert = x509.load_der_x509_certificate(raw_cert)
    issuer_orgs = _name_values(cert.issuer, NameOID.ORGANIZATION_NAME)
    issuer_common_names = _name_values(cert.issuer, NameOID.COMMON_NAME)
    if BAMBU_TLS_ISSUER_ORG not in issuer_orgs and "BBL CA" not in issuer_common_names:
        return None
    common_names = _name_values(cert.subject, NameOID.COMMON_NAME)
    if not common_names:
        return None
    return common_names[0]


def _read_tls_certificate(host: str, port: int, timeout_s: float) -> bytes:
    raw_socket = socket.create_connection((host, port), timeout=timeout_s)
    context = ssl.create_default_context()
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    with raw_socket, context.wrap_socket(raw_socket, server_hostname=host) as tls_socket:
        cert = tls_socket.getpeercert(binary_form=True)
    if cert is None:
        raise BambuTlsError(f"TLS peer on {host}:{port} did not provide a certificate")
    return cert


def _name_values(name: x509.Name, oid: ObjectIdentifier) -> tuple[str, ...]:
    return tuple(attribute.value for attribute in name.get_attributes_for_oid(oid) if isinstance(attribute.value, str))
