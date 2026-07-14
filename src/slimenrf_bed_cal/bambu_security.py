from __future__ import annotations

import ipaddress
import socket
from dataclasses import dataclass
from typing import Final, override

from slimenrf_bed_cal.bambu_masking import mask_serial
from slimenrf_bed_cal.bambu_tls import BambuTlsError, read_bambu_identity_from_tls

PRIVATE_LAN_NETWORKS: Final = (
    ipaddress.IPv4Network("10.0.0.0/8"),
    ipaddress.IPv4Network("172.16.0.0/12"),
    ipaddress.IPv4Network("192.168.0.0/16"),
)


@dataclass(frozen=True, slots=True)
class BambuTargetError(Exception):
    reason: str

    @override
    def __str__(self) -> str:
        return self.reason


def validate_self_signed_bambu_target(
    host: str,
    port: int,
    serial: str,
    *,
    fingerprint_sha256: str | None,
) -> str:
    addresses = resolve_host_addresses(host)
    lan_addresses = tuple(address for address in addresses if is_lan_address(address))
    if not lan_addresses:
        raise BambuTargetError(f"{host!r} does not resolve to a private or link-local LAN address")
    non_lan_addresses = tuple(address for address in addresses if not is_lan_address(address))
    if non_lan_addresses:
        formatted = ", ".join(str(address) for address in non_lan_addresses)
        raise BambuTargetError(f"{host!r} also resolves to non-LAN address(es): {formatted}")
    pinned_host = str(lan_addresses[0])
    try:
        identity = read_bambu_identity_from_tls(pinned_host, port)
    except BambuTlsError as exc:
        raise BambuTargetError(str(exc)) from exc
    if fingerprint_sha256 is not None:
        expected_fingerprint = normalize_fingerprint(fingerprint_sha256)
        if identity.fingerprint_sha256 != expected_fingerprint:
            raise BambuTargetError("TLS certificate fingerprint does not match configured fingerprint")
    certificate_serial = identity.serial
    if certificate_serial is None:
        raise BambuTargetError(f"TLS certificate on {pinned_host}:{port} is not a Bambu printer certificate")
    if certificate_serial != serial:
        cert_serial = mask_serial(certificate_serial)
        configured_serial = mask_serial(serial)
        raise BambuTargetError(
            f"TLS certificate serial {cert_serial!r} does not match configured serial {configured_serial!r}"
        )
    return pinned_host


def normalize_fingerprint(value: str) -> str:
    return value.strip().lower().replace(":", "")


def resolve_host_addresses(host: str) -> tuple[ipaddress.IPv4Address | ipaddress.IPv6Address, ...]:
    try:
        infos = socket.getaddrinfo(host, None, 0, socket.SOCK_STREAM)
    except socket.gaierror as exc:
        raise BambuTargetError(f"could not resolve host {host!r}: {exc}") from exc
    addresses: list[ipaddress.IPv4Address | ipaddress.IPv6Address] = []
    for info in infos:
        sockaddr = info[4]
        try:
            addresses.append(ipaddress.ip_address(str(sockaddr[0])))
        except ValueError:
            continue
    if not addresses:
        raise BambuTargetError(f"could not resolve host {host!r} to an IP address")
    return tuple(dict.fromkeys(addresses))


def is_lan_address(address: ipaddress.IPv4Address | ipaddress.IPv6Address) -> bool:
    match address:  # noqa: RUF100  # noqa: MATCH_OK
        case ipaddress.IPv4Address():
            return address.is_link_local or any(address in network for network in PRIVATE_LAN_NETWORKS)
        case ipaddress.IPv6Address():
            return address.is_link_local or address.is_private
