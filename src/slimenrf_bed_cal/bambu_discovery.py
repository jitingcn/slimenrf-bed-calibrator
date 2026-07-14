from __future__ import annotations

import select
import socket
import struct
import time
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Final, override
from urllib.parse import urlparse

from slimenrf_bed_cal.bambu_tls import DEFAULT_TLS_PORT, BambuTlsError, read_bambu_serial_from_tls

BAMBU_DISCOVERY_PORTS: Final = (1990, 2021, 1900)
BAMBU_DISCOVERY_URN: Final = "urn:bambulab-com:device:3dprinter"
SSDP_MULTICAST_GROUP: Final = "239.255.255.250"
BROADCAST_HOST: Final = "255.255.255.255"

type SsdpHeaders = dict[str, str]


@dataclass(frozen=True, slots=True)
class BambuDiscoveryError(Exception):
    action: str
    reason: str

    @override
    def __str__(self) -> str:
        return f"{self.action} failed: {self.reason}"


@dataclass(frozen=True, slots=True)
class BambuDiscoveryPacket:
    serial: str
    location: str


@dataclass(frozen=True, slots=True)
class BambuDiscoveredPrinter:
    serial: str
    location: str
    source_host: str


@dataclass(frozen=True, slots=True)
class BambuDiscoveryDatagram:
    payload: bytes
    source_host: str


def parse_bambu_discovery_packet(raw: bytes) -> BambuDiscoveryPacket | None:
    text = raw.decode("utf-8", errors="replace")
    headers = _parse_ssdp_headers(text)
    notification_type = headers.get("nt") or headers.get("st") or ""
    unique_service_name = headers.get("usn")
    location = headers.get("location")
    if BAMBU_DISCOVERY_URN not in notification_type or unique_service_name is None or location is None:
        return None
    serial = _serial_from_usn(unique_service_name)
    if serial is None:
        return None
    return BambuDiscoveryPacket(serial=serial, location=location)


def find_bambu_serial(datagrams: Sequence[BambuDiscoveryDatagram], host: str) -> str | None:
    target_hosts = _target_hosts(host)
    for datagram in datagrams:
        packet = parse_bambu_discovery_packet(datagram.payload)
        if packet is None:
            continue
        if _matches_target(packet, datagram.source_host, target_hosts):
            return packet.serial
    return None


def discover_bambu_printers(timeout_s: float = 8.0) -> tuple[BambuDiscoveredPrinter, ...]:
    failures: list[str] = []
    sockets = _open_discovery_sockets(failures)
    if not sockets:
        raise BambuDiscoveryError("discover printers", "; ".join(failures) or "could not open UDP discovery sockets")
    send_discovery_requests(sockets)
    printers: dict[str, BambuDiscoveredPrinter] = {}
    deadline = time.monotonic() + timeout_s
    try:
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                break
            readable, _, _ = select.select(sockets, [], [], remaining)
            for udp_socket in readable:
                try:
                    payload, address = udp_socket.recvfrom(4096)
                except OSError:
                    continue
                packet = parse_bambu_discovery_packet(payload)
                if packet is None:
                    continue
                printers[packet.serial] = BambuDiscoveredPrinter(
                    serial=packet.serial,
                    location=packet.location,
                    source_host=address[0],
                )
    finally:
        for udp_socket in sockets:
            udp_socket.close()
    return tuple(printers.values())


def discover_bambu_serial(host: str, port: int = DEFAULT_TLS_PORT, timeout_s: float = 8.0) -> str:
    tls_error: BambuDiscoveryError | None = None
    try:
        serial = read_bambu_serial_from_tls(host, port, timeout_s=min(timeout_s, 5.0))
    except BambuTlsError as exc:
        tls_error = BambuDiscoveryError("discover serial", str(exc))
    else:
        if serial is not None:
            return serial
    try:
        return _discover_bambu_serial_from_udp(host, timeout_s)
    except BambuDiscoveryError as exc:
        if tls_error is None:
            raise
        raise BambuDiscoveryError("discover serial", f"{tls_error.reason}; {exc.reason}") from exc


def _discover_bambu_serial_from_udp(host: str, timeout_s: float = 8.0) -> str:
    target_hosts = _target_hosts(host)
    datagrams_seen = 0
    failures: list[str] = []
    sockets = _open_discovery_sockets(failures)
    if not sockets:
        raise BambuDiscoveryError("discover serial", "; ".join(failures) or "could not open UDP discovery sockets")
    send_discovery_requests(sockets)
    deadline = time.monotonic() + timeout_s
    try:
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                break
            readable, _, _ = select.select(sockets, [], [], remaining)
            for udp_socket in readable:
                try:
                    payload, address = udp_socket.recvfrom(4096)
                except OSError:
                    continue
                datagram = BambuDiscoveryDatagram(payload=payload, source_host=address[0])
                packet = parse_bambu_discovery_packet(datagram.payload)
                if packet is None:
                    continue
                datagrams_seen += 1
                if _matches_target(packet, datagram.source_host, target_hosts):
                    return packet.serial
    finally:
        for udp_socket in sockets:
            udp_socket.close()
    if datagrams_seen:
        raise BambuDiscoveryError(
            "discover serial",
            f"saw {datagrams_seen} Bambu discovery packet(s), but none matched host {host!r}",
        )
    raise BambuDiscoveryError(
        "discover serial",
        f"no Bambu discovery packet for host {host!r}; pass BAMBU_SERIAL / --serial if discovery is blocked",
    )


def _parse_ssdp_headers(text: str) -> SsdpHeaders:
    headers: SsdpHeaders = {}
    for line in text.splitlines():
        if ":" not in line:
            continue
        name, value = line.split(":", 1)
        headers[name.strip().lower()] = value.strip()
    return headers


def _serial_from_usn(value: str) -> str | None:
    serial = value.strip().split("::", maxsplit=1)[0].removeprefix("uuid:").strip()
    if serial == "":
        return None
    return serial


def _target_hosts(host: str) -> frozenset[str]:
    targets = {_normalize_host(host)}
    try:
        infos = socket.getaddrinfo(host, None, type=socket.SOCK_DGRAM)
    except socket.gaierror:
        return frozenset(targets)
    for info in infos:
        sockaddr = info[4]
        targets.add(str(sockaddr[0]))
    return frozenset(targets)


def _normalize_host(value: str) -> str:
    text = value.strip()
    parsed = urlparse(text if "://" in text else f"//{text}")
    return parsed.hostname or text


def _matches_target(packet: BambuDiscoveryPacket, source_host: str, target_hosts: frozenset[str]) -> bool:
    location_host = _normalize_host(packet.location)
    return location_host in target_hosts or source_host in target_hosts


def send_discovery_requests(
    sockets: Sequence[socket.socket],
    hosts: Sequence[str] = (SSDP_MULTICAST_GROUP, BROADCAST_HOST),
    ports: Sequence[int] = BAMBU_DISCOVERY_PORTS,
) -> None:
    payload = (
        "M-SEARCH * HTTP/1.1\r\n"
        f"HOST: {SSDP_MULTICAST_GROUP}:1900\r\n"
        'MAN: "ssdp:discover"\r\n'
        "MX: 1\r\n"
        f"ST: {BAMBU_DISCOVERY_URN}\r\n"
        "\r\n"
    ).encode()
    for udp_socket in sockets:
        for host in hosts:
            for port in ports:
                try:
                    _ = udp_socket.sendto(payload, (host, port))
                except OSError as exc:
                    _ = exc


def _open_discovery_sockets(failures: list[str]) -> list[socket.socket]:
    sockets: list[socket.socket] = []
    for port in BAMBU_DISCOVERY_PORTS:
        try:
            udp_socket = _open_discovery_socket(port)
        except OSError as exc:
            failures.append(f"udp/{port}: {exc}")
        else:
            sockets.append(udp_socket)
    return sockets


def _open_discovery_socket(port: int) -> socket.socket:
    udp_socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        udp_socket.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        udp_socket.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
        reuse_port = getattr(socket, "SO_REUSEPORT", None)
        if reuse_port is not None:
            try:
                udp_socket.setsockopt(socket.SOL_SOCKET, reuse_port, 1)
            except OSError as exc:
                _ = exc
        udp_socket.bind(("", port))
        _join_ssdp_multicast(udp_socket)
    except OSError:
        udp_socket.close()
        raise
    return udp_socket


def _join_ssdp_multicast(udp_socket: socket.socket) -> None:
    membership = struct.pack("=4sl", socket.inet_aton(SSDP_MULTICAST_GROUP), socket.INADDR_ANY)
    try:
        udp_socket.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP, membership)
    except OSError as exc:
        _ = exc
