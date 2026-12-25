//! Cross-platform Bambu Lab LAN printer discovery via UDP SSDP and parallel `/24` TLS probing.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use thiserror::Error;
use tokio::sync::Semaphore;

use crate::bambu::security::{
    is_lan_ip, read_bambu_identity_from_tls, resolve_and_validate_lan_ip,
};
use crate::masking::{mask_fingerprint, mask_serial};

pub const BAMBU_DISCOVERY_PORTS: &[u16] = &[1990, 2021, 1900];
pub const BAMBU_DISCOVERY_URN: &str = "urn:bambulab-com:device:3dprinter";
const SSDP_MULTICAST_V4: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
const BROADCAST_V4: Ipv4Addr = Ipv4Addr::new(255, 255, 255, 255);

/// Error raised when LAN discovery cannot find or disambiguate a Bambu printer.
#[derive(Debug, Error)]
#[error("discover {action} failed: {reason}")]
pub struct DiscoveryError {
    pub action: String,
    pub reason: String,
}

/// One Bambu printer discovered on the private LAN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredPrinter {
    pub host: String,
    #[serde(default, skip_serializing)]
    pub serial: String,
    pub masked_serial: String,
    pub port: u16,
    pub masked_fingerprint: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SsdpPacket {
    pub serial: String,
}

/// Parses a Bambu SSDP `NOTIFY` or `M-SEARCH` response datagram.
#[must_use]
pub fn parse_bambu_ssdp_packet(raw: &[u8]) -> Option<SsdpPacket> {
    let text = String::from_utf8_lossy(raw);
    let mut nt = None;
    let mut st = None;
    let mut usn = None;
    let mut location = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "nt" => nt = Some(value),
            "st" => st = Some(value),
            "usn" => usn = Some(value),
            "location" => location = Some(value),
            _ => {}
        }
    }
    let kind = nt.or(st)?;
    if !kind.contains(BAMBU_DISCOVERY_URN) {
        return None;
    }
    let _ = location?;
    let serial = usn?
        .split("::")
        .next()?
        .trim()
        .strip_prefix("uuid:")
        .unwrap_or_else(|| {
            usn.unwrap_or_default()
                .split("::")
                .next()
                .unwrap_or_default()
        })
        .trim();
    if serial.is_empty() {
        return None;
    }
    Some(SsdpPacket {
        serial: serial.to_owned(),
    })
}

/// Discovers Bambu printers on the local private network using both UDP SSDP and `/24` TLS scan.
pub async fn discover_printers_lan(port: u16) -> Vec<DiscoveredPrinter> {
    let (ssdp, tls) = tokio::join!(
        tokio::task::spawn_blocking(move || discover_via_ssdp(Duration::from_millis(1600), port)),
        discover_via_tls_scan(port, Duration::from_millis(900), 64)
    );
    let mut merged: BTreeMap<String, DiscoveredPrinter> = BTreeMap::new();
    if let Ok(list) = ssdp {
        for p in list {
            merged.insert(p.serial.clone(), p);
        }
    }
    for p in tls {
        merged.insert(p.serial.clone(), p);
    }
    merged.into_values().collect()
}

/// Detects a printer's serial from its TLS certificate first, falling back to LAN SSDP.
pub async fn discover_serial_for_host(
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<String, DiscoveryError> {
    let ip = resolve_and_validate_lan_ip(host).map_err(|err| DiscoveryError {
        action: "serial".to_owned(),
        reason: err.to_string(),
    })?;
    let tls_err =
        match read_bambu_identity_from_tls(ip, port, timeout.min(Duration::from_secs(5))).await {
            Ok(id) => {
                if let Some(serial) = id.serial {
                    return Ok(serial);
                }
                None
            }
            Err(err) => Some(err.to_string()),
        };
    let host_str = ip.to_string();
    let ssdp = tokio::task::spawn_blocking(move || discover_via_ssdp(timeout, port))
        .await
        .unwrap_or_default();
    if let Some(found) = ssdp.into_iter().find(|p| p.host == host_str) {
        return Ok(found.serial);
    }
    let reason = match tls_err {
        Some(err) => format!("{err}; no matching Bambu SSDP response for {host}"),
        None => {
            format!("no Bambu serial found for {host}; verify LAN mode or enter serial manually")
        }
    };
    Err(DiscoveryError {
        action: "serial".to_owned(),
        reason,
    })
}

fn discover_via_ssdp(timeout: Duration, mqtt_port: u16) -> Vec<DiscoveredPrinter> {
    let mut sockets = Vec::new();
    for &port in BAMBU_DISCOVERY_PORTS {
        if let Ok(sock) = open_ssdp_socket(port) {
            sockets.push(sock);
        }
    }
    if sockets.is_empty()
        && let Ok(sock) = open_ssdp_socket(0)
    {
        sockets.push(sock);
    }
    let request = format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: {SSDP_MULTICAST_V4}:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {BAMBU_DISCOVERY_URN}\r\n\r\n"
    );
    for sock in &sockets {
        for target_ip in [SSDP_MULTICAST_V4, BROADCAST_V4] {
            for &port in BAMBU_DISCOVERY_PORTS {
                let _ = sock.send_to(request.as_bytes(), SocketAddrV4::new(target_ip, port));
            }
        }
    }

    let mut found: BTreeMap<String, DiscoveredPrinter> = BTreeMap::new();
    let deadline = Instant::now() + timeout;
    let mut buf = [0u8; 4096];
    while Instant::now() < deadline {
        let mut received_any = false;
        for sock in &sockets {
            match sock.recv_from(&mut buf) {
                Ok((n, src)) => {
                    received_any = true;
                    if let Some(packet) = parse_bambu_ssdp_packet(&buf[..n])
                        && is_lan_ip(src.ip())
                    {
                        let host = src.ip().to_string();
                        found.insert(
                            packet.serial.clone(),
                            DiscoveredPrinter {
                                host,
                                masked_serial: mask_serial(&packet.serial),
                                serial: packet.serial,
                                port: mqtt_port,
                                masked_fingerprint: None,
                                source: "ssdp".to_owned(),
                            },
                        );
                    }
                }
                Err(err)
                    if err.kind() == std::io::ErrorKind::WouldBlock
                        || err.kind() == std::io::ErrorKind::TimedOut => {}
                Err(_) => {}
            }
        }
        if !received_any {
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    found.into_values().collect()
}

fn open_ssdp_socket(port: u16) -> std::io::Result<UdpSocket> {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    sock.set_reuse_address(true)?;
    sock.set_broadcast(true)?;
    sock.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())?;
    let udp: UdpSocket = sock.into();
    let _ = udp.join_multicast_v4(&SSDP_MULTICAST_V4, &Ipv4Addr::UNSPECIFIED);
    udp.set_nonblocking(true)?;
    Ok(udp)
}

async fn discover_via_tls_scan(
    port: u16,
    host_timeout: Duration,
    max_concurrency: usize,
) -> Vec<DiscoveredPrinter> {
    let Some(local_v4) = detect_primary_lan_ipv4() else {
        return Vec::new();
    };
    let [a, b, c, _] = local_v4.octets();
    let semaphore = std::sync::Arc::new(Semaphore::new(max_concurrency.max(1)));
    let mut handles = Vec::with_capacity(254);

    for host_octet in 1u8..=254 {
        let ip = IpAddr::V4(Ipv4Addr::new(a, b, c, host_octet));
        if !is_lan_ip(ip) {
            continue;
        }
        let permit_sem = std::sync::Arc::clone(&semaphore);
        handles.push(tokio::spawn(async move {
            let Ok(_permit) = permit_sem.acquire_owned().await else {
                return None;
            };
            let identity = read_bambu_identity_from_tls(ip, port, host_timeout)
                .await
                .ok()?;
            let serial = identity.serial?;
            Some(DiscoveredPrinter {
                host: ip.to_string(),
                masked_serial: mask_serial(&serial),
                serial,
                port,
                masked_fingerprint: Some(mask_fingerprint(&identity.fingerprint_sha256)),
                source: "tls".to_owned(),
            })
        }));
    }

    let mut printers = BTreeMap::new();
    for handle in handles {
        if let Ok(Some(printer)) = handle.await {
            printers.insert(printer.serial.clone(), printer);
        }
    }
    printers.into_values().collect()
}

fn detect_primary_lan_ipv4() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))).ok()?;
    sock.connect(SocketAddr::from((Ipv4Addr::new(8, 8, 8, 8), 80)))
        .ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if v4.is_private() => Some(v4),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ssdp_notify_and_search_responses() {
        let notify = concat!(
            "NOTIFY * HTTP/1.1\r\n",
            "NT: urn:bambulab-com:device:3dprinter\r\n",
            "USN: uuid:0309AA000000000::urn:bambulab-com:device:3dprinter\r\n",
            "Location: http://192.168.1.50/description.xml\r\n\r\n"
        );
        let parsed = parse_bambu_ssdp_packet(notify.as_bytes()).expect("notify");
        assert_eq!(parsed.serial, "0309AA000000000");

        let resp = concat!(
            "HTTP/1.1 200 OK\r\n",
            "ST: urn:bambulab-com:device:3dprinter\r\n",
            "USN: uuid:0309AA000000004::urn:bambulab-com:device:3dprinter\r\n",
            "Location: http://192.168.1.51/description.xml\r\n\r\n"
        );
        let parsed2 = parse_bambu_ssdp_packet(resp.as_bytes()).expect("resp");
        assert_eq!(parsed2.serial, "0309AA000000004");
    }
}
