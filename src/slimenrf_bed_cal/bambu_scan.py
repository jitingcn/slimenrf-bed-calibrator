from __future__ import annotations

import ipaddress
import socket
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from typing import Final

from slimenrf_bed_cal.bambu_discovery import BambuDiscoveredPrinter
from slimenrf_bed_cal.bambu_security import is_lan_address
from slimenrf_bed_cal.bambu_tls import DEFAULT_TLS_PORT, BambuTlsError, read_bambu_serial_from_tls

MAX_SCAN_PREFIX: Final = 24
DEFAULT_HOST_TIMEOUT_S: Final = 1.0
DEFAULT_SCAN_WORKERS: Final = 64


@dataclass(frozen=True, slots=True)
class BambuScanConfig:
    port: int = DEFAULT_TLS_PORT
    host_timeout_s: float = DEFAULT_HOST_TIMEOUT_S
    workers: int = DEFAULT_SCAN_WORKERS
    networks: tuple[ipaddress.IPv4Network, ...] = ()


def discover_bambu_printers_from_tls(config: BambuScanConfig | None = None) -> tuple[BambuDiscoveredPrinter, ...]:
    scan_config = config or BambuScanConfig()
    networks = scan_config.networks or local_ipv4_networks()
    hosts = tuple(_network_hosts(networks))
    if not hosts:
        return ()
    workers = min(max(1, scan_config.workers), len(hosts))
    printers: dict[str, BambuDiscoveredPrinter] = {}

    def probe(host: str) -> BambuDiscoveredPrinter | None:
        return _probe_bambu_tls(host, scan_config)

    with ThreadPoolExecutor(max_workers=workers) as pool:
        results = pool.map(probe, hosts)
        for printer in results:
            if printer is not None:
                printers[printer.serial] = printer
    return tuple(printers.values())


def _network_hosts(networks: tuple[ipaddress.IPv4Network, ...]) -> tuple[str, ...]:
    return tuple(str(host) for network in networks if network.prefixlen >= MAX_SCAN_PREFIX for host in network.hosts())


def local_ipv4_networks() -> tuple[ipaddress.IPv4Network, ...]:
    default_address = _default_ipv4_address()
    if default_address is not None and _is_scannable_address(default_address):
        return (_scan_network(default_address),)
    return tuple(
        dict.fromkeys(
            _scan_network(address) for address in _hostname_ipv4_addresses() if _is_scannable_address(address)
        )
    )


def _scan_network(address: ipaddress.IPv4Address) -> ipaddress.IPv4Network:
    return ipaddress.IPv4Network(f"{address}/{MAX_SCAN_PREFIX}", strict=False)


def _is_scannable_address(address: ipaddress.IPv4Address) -> bool:
    return is_lan_address(address) and not address.is_link_local


def _default_ipv4_address() -> ipaddress.IPv4Address | None:
    udp_socket = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        udp_socket.connect(("8.8.8.8", 80))
        return ipaddress.IPv4Address(udp_socket.getsockname()[0])
    except (OSError, ValueError):
        return None
    finally:
        udp_socket.close()


def _hostname_ipv4_addresses() -> tuple[ipaddress.IPv4Address, ...]:
    try:
        infos = socket.getaddrinfo(socket.gethostname(), None, type=socket.SOCK_DGRAM)
    except socket.gaierror:
        return ()
    addresses: list[ipaddress.IPv4Address] = []
    for info in infos:
        sockaddr = info[4]
        try:
            addresses.append(ipaddress.IPv4Address(str(sockaddr[0])))
        except ipaddress.AddressValueError:
            continue
    return tuple(addresses)


def _probe_bambu_tls(host: str, config: BambuScanConfig) -> BambuDiscoveredPrinter | None:
    try:
        serial = read_bambu_serial_from_tls(host, config.port, timeout_s=config.host_timeout_s)
    except BambuTlsError:
        return None
    if serial is None:
        return None
    return BambuDiscoveredPrinter(serial=serial, location=f"tls://{host}:{config.port}", source_host=host)
