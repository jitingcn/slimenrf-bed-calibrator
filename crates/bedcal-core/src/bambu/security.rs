//! LAN-only address checks, Bambu X.509 certificate verification, and TLS fingerprint pinning.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as TlsError, SignatureScheme};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use x509_parser::oid_registry::{OID_X509_COMMON_NAME, OID_X509_ORGANIZATION_NAME};
use x509_parser::prelude::*;

use crate::masking::{mask_serial, normalize_fingerprint};

pub const BAMBU_TLS_ISSUER_ORG: &str = "BBL Technologies Co., Ltd";
pub const BAMBU_TLS_ISSUER_CN: &str = "BBL CA";
pub const DEFAULT_TLS_PORT: u16 = 8883;

/// Validation error when checking a Bambu LAN endpoint or its TLS certificate.
#[derive(Debug, Error)]
#[error("{0}")]
pub struct BambuTargetError(pub String);

/// Identity extracted from a Bambu printer's TLS leaf certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BambuTlsIdentity {
    pub serial: Option<String>,
    pub fingerprint_sha256: String,
}

fn ring_provider() -> Arc<rustls::crypto::CryptoProvider> {
    static PROVIDER: std::sync::OnceLock<Arc<rustls::crypto::CryptoProvider>> =
        std::sync::OnceLock::new();
    Arc::clone(PROVIDER.get_or_init(|| {
        #[expect(
            deprecated,
            reason = "ring avoids aws-lc-rs CMake/NASM build requirements on Windows"
        )]
        Arc::new(rustls::crypto::ring::default_provider())
    }))
}

/// Ensures the `ring` rustls crypto provider is installed once per process.
pub fn ensure_rustls_provider() {
    #[expect(
        deprecated,
        reason = "ring avoids aws-lc-rs CMake/NASM build requirements on Windows"
    )]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Returns true only for private RFC1918 or link-local IPv4/IPv6 addresses (unwrapping IPv4-mapped IPv6).
#[must_use]
pub fn is_lan_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => is_lan_ipv4(v4),
        IpAddr::V6(v6) => is_lan_ipv6(v6),
    }
}

#[must_use]
fn is_lan_ipv4(v4: Ipv4Addr) -> bool {
    !v4.is_loopback()
        && !v4.is_multicast()
        && !v4.is_unspecified()
        && (v4.is_private() || v4.is_link_local())
}

#[must_use]
fn is_lan_ipv6(v6: Ipv6Addr) -> bool {
    !v6.is_loopback()
        && !v6.is_multicast()
        && !v6.is_unspecified()
        && (v6.is_unique_local() || v6.is_unicast_link_local())
}

/// Resolves `host` and validates that every returned IP is a private or link-local LAN address.
pub fn resolve_and_validate_lan_ip(host: &str) -> Result<IpAddr, BambuTargetError> {
    let trimmed = host.trim();
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return validate_resolved_ips(trimmed, &[ip]);
    }
    let addrs: Vec<IpAddr> = (trimmed, 0u16)
        .to_socket_addrs()
        .map_err(|err| BambuTargetError(format!("could not resolve host '{trimmed}': {err}")))?
        .map(|s| s.ip())
        .collect();
    validate_resolved_ips(trimmed, &addrs)
}

/// Pure validation helper rejecting non-LAN and mixed LAN/public DNS responses.
pub fn validate_resolved_ips(host: &str, ips: &[IpAddr]) -> Result<IpAddr, BambuTargetError> {
    if ips.is_empty() {
        return Err(BambuTargetError(format!(
            "could not resolve host '{host}' to an IP address"
        )));
    }
    let lan: Vec<IpAddr> = ips.iter().copied().filter(|ip| is_lan_ip(*ip)).collect();
    if lan.is_empty() {
        return Err(BambuTargetError(format!(
            "'{host}' does not resolve to a private or link-local LAN address"
        )));
    }
    let non_lan: Vec<String> = ips
        .iter()
        .copied()
        .filter(|ip| !is_lan_ip(*ip))
        .map(|ip| ip.to_string())
        .collect();
    if !non_lan.is_empty() {
        return Err(BambuTargetError(format!(
            "'{host}' also resolves to non-LAN address(es): {}",
            non_lan.join(", ")
        )));
    }
    Ok(lan[0].to_canonical())
}

/// Extracts the Bambu printer serial from a DER-encoded X.509 certificate, verifying the BBL issuer.
#[must_use]
pub fn bambu_serial_from_der_cert(der: &[u8]) -> Option<String> {
    let (_, cert) = X509Certificate::from_der(der).ok()?;
    let issuer_ok = cert.issuer().iter_attributes().any(|attr| {
        let Ok(value) = attr.as_str() else {
            return false;
        };
        (*attr.attr_type() == OID_X509_ORGANIZATION_NAME && value == BAMBU_TLS_ISSUER_ORG)
            || (*attr.attr_type() == OID_X509_COMMON_NAME && value == BAMBU_TLS_ISSUER_CN)
    });
    if !issuer_ok {
        return None;
    }
    cert.subject().iter_attributes().find_map(|attr| {
        if *attr.attr_type() == OID_X509_COMMON_NAME {
            attr.as_str().ok().map(str::to_owned)
        } else {
            None
        }
    })
}

/// Computes the lowercase hex SHA-256 fingerprint of a DER-encoded certificate.
#[must_use]
pub fn cert_sha256_hex(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Validates a resolved LAN target against its TLS certificate serial and optional fingerprint pin.
pub async fn validate_self_signed_bambu_target(
    host: &str,
    port: u16,
    expected_serial: &str,
    expected_fingerprint: Option<&str>,
    timeout: Duration,
) -> Result<(IpAddr, BambuTlsIdentity), BambuTargetError> {
    let pinned_ip = resolve_and_validate_lan_ip(host)?;
    let identity = read_bambu_identity_from_tls(pinned_ip, port, timeout).await?;
    verify_identity_against_expectations(
        &identity,
        pinned_ip,
        port,
        expected_serial,
        expected_fingerprint,
    )?;
    Ok((pinned_ip, identity))
}

/// Pure identity verification shared between pre-probe checks and unit tests.
pub fn verify_identity_against_expectations(
    identity: &BambuTlsIdentity,
    pinned_ip: IpAddr,
    port: u16,
    expected_serial: &str,
    expected_fingerprint: Option<&str>,
) -> Result<(), BambuTargetError> {
    if let Some(fp) = expected_fingerprint.filter(|s| !s.trim().is_empty()) {
        let expected = normalize_fingerprint(fp);
        if identity.fingerprint_sha256 != expected {
            return Err(BambuTargetError(
                "TLS certificate fingerprint does not match configured fingerprint".to_owned(),
            ));
        }
    }
    let Some(cert_serial) = identity.serial.as_deref() else {
        return Err(BambuTargetError(format!(
            "TLS certificate on {pinned_ip}:{port} is not a Bambu printer certificate"
        )));
    };
    if cert_serial != expected_serial {
        return Err(BambuTargetError(format!(
            "TLS certificate serial '{}' does not match configured serial '{}'",
            mask_serial(cert_serial),
            mask_serial(expected_serial)
        )));
    }
    Ok(())
}

/// Probes a LAN host's TLS endpoint to extract its Bambu certificate serial and SHA-256 fingerprint.
pub async fn read_bambu_identity_from_tls(
    ip: IpAddr,
    port: u16,
    timeout: Duration,
) -> Result<BambuTlsIdentity, BambuTargetError> {
    ensure_rustls_provider();
    let addr = SocketAddr::new(ip, port);
    let tcp = tokio::time::timeout(timeout, TcpStream::connect(addr))
        .await
        .map_err(|_| BambuTargetError(format!("TLS probe timed out on {addr}")))?
        .map_err(|err| BambuTargetError(format!("TLS connect failed on {addr}: {err}")))?;

    let probe_config = ClientConfig::builder_with_provider(ring_provider())
        .with_safe_default_protocol_versions()
        .map_err(|err| BambuTargetError(format!("TLS protocol setup failed: {err}")))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(ProbeOnlyVerifier))
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(probe_config));
    let server_name = ServerName::IpAddress(ip.into());
    let tls_stream = tokio::time::timeout(timeout, connector.connect(server_name, tcp))
        .await
        .map_err(|_| BambuTargetError(format!("TLS handshake timed out on {addr}")))?
        .map_err(|err| BambuTargetError(format!("TLS handshake failed on {addr}: {err}")))?;

    let (_, session) = tls_stream.get_ref();
    let cert = session
        .peer_certificates()
        .and_then(|certs| certs.first())
        .ok_or_else(|| {
            BambuTargetError(format!("TLS peer on {addr} did not provide a certificate"))
        })?;
    Ok(BambuTlsIdentity {
        serial: bambu_serial_from_der_cert(cert.as_ref()),
        fingerprint_sha256: cert_sha256_hex(cert.as_ref()),
    })
}

/// Builds a `rustls::ClientConfig` for Bambu LAN MQTT connections.
///
/// When `insecure_tls` is true (Bambu LAN self-signed mode), enforces BBL issuer, matching printer
/// serial CN, optional SHA-256 fingerprint pin, and cryptographic handshake signature verification
/// during the actual MQTT TLS handshake itself.
pub fn build_bambu_tls_config(
    expected_serial: String,
    expected_fingerprint: Option<String>,
    insecure_tls: bool,
) -> Result<Arc<ClientConfig>, BambuTargetError> {
    ensure_rustls_provider();
    if insecure_tls {
        let verifier = BambuSelfSignedVerifier {
            expected_serial,
            expected_fingerprint: expected_fingerprint
                .filter(|s| !s.trim().is_empty())
                .map(|s| normalize_fingerprint(&s)),
        };
        let config = ClientConfig::builder_with_provider(ring_provider())
            .with_safe_default_protocol_versions()
            .map_err(|err| BambuTargetError(format!("TLS protocol setup failed: {err}")))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        return Ok(Arc::new(config));
    }

    let mut roots = rustls::RootCertStore::empty();
    let native = rustls_native_certs::load_native_certs();
    for cert in native.certs {
        let _ = roots.add(cert);
    }
    let normalized_fp = expected_fingerprint
        .filter(|s| !s.trim().is_empty())
        .map(|s| normalize_fingerprint(&s));
    if let Some(fp) = normalized_fp {
        let inner = rustls::client::WebPkiServerVerifier::builder_with_provider(
            Arc::new(roots),
            ring_provider(),
        )
        .build()
        .map_err(|err| BambuTargetError(format!("WebPKI verifier setup failed: {err}")))?;
        let verifier = PinnedWebPkiVerifier {
            inner,
            expected_fingerprint: fp,
        };
        let config = ClientConfig::builder_with_provider(ring_provider())
            .with_safe_default_protocol_versions()
            .map_err(|err| BambuTargetError(format!("TLS protocol setup failed: {err}")))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        return Ok(Arc::new(config));
    }
    let config = ClientConfig::builder_with_provider(ring_provider())
        .with_safe_default_protocol_versions()
        .map_err(|err| BambuTargetError(format!("TLS protocol setup failed: {err}")))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

#[derive(Debug)]
struct PinnedWebPkiVerifier {
    inner: Arc<rustls::client::WebPkiServerVerifier>,
    expected_fingerprint: String,
}

impl ServerCertVerifier for PinnedWebPkiVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let verified = self.inner.verify_server_cert(
            end_entity,
            intermediates,
            server_name,
            ocsp_response,
            now,
        )?;
        let actual_fp = cert_sha256_hex(end_entity.as_ref());
        if actual_fp != self.expected_fingerprint {
            return Err(TlsError::General(
                "TLS certificate fingerprint mismatch".to_owned(),
            ));
        }
        Ok(verified)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

#[derive(Debug)]
struct ProbeOnlyVerifier;

impl ServerCertVerifier for ProbeOnlyVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &ring_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &ring_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        ring_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[derive(Debug)]
struct BambuSelfSignedVerifier {
    expected_serial: String,
    expected_fingerprint: Option<String>,
}

impl ServerCertVerifier for BambuSelfSignedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let fp = cert_sha256_hex(end_entity.as_ref());
        if let Some(expected_fp) = &self.expected_fingerprint
            && &fp != expected_fp
        {
            return Err(TlsError::General(
                "TLS certificate fingerprint mismatch".to_owned(),
            ));
        }
        let Some(serial) = bambu_serial_from_der_cert(end_entity.as_ref()) else {
            return Err(TlsError::General(
                "TLS certificate is not a Bambu printer certificate".to_owned(),
            ));
        };
        if serial != self.expected_serial {
            return Err(TlsError::General(format!(
                "TLS certificate serial '{}' does not match configured serial '{}'",
                mask_serial(&serial),
                mask_serial(&self.expected_serial)
            )));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &ring_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &ring_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        ring_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};

    fn make_self_signed_der(cn: &str, issuer_cn: &str) -> Vec<u8> {
        let mut params = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, cn);
        params.distinguished_name = dn;
        let issuer_key = KeyPair::generate().expect("key");
        let mut issuer_params = CertificateParams::default();
        let mut issuer_dn = DistinguishedName::new();
        issuer_dn.push(DnType::CommonName, issuer_cn);
        issuer_params.distinguished_name = issuer_dn;
        issuer_params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let issuer_cert = issuer_params.self_signed(&issuer_key).expect("ca");
        let leaf_key = KeyPair::generate().expect("leaf key");
        let leaf = params
            .signed_by(&leaf_key, &issuer_cert, &issuer_key)
            .expect("sign");
        leaf.der().to_vec()
    }

    #[test]
    fn extracts_serial_only_for_bambu_issuer() {
        let good = make_self_signed_der("0309AA000000003", "BBL CA");
        assert_eq!(
            bambu_serial_from_der_cert(&good).as_deref(),
            Some("0309AA000000003")
        );

        let foreign = make_self_signed_der("router", "Random CA");
        assert_eq!(bambu_serial_from_der_cert(&foreign), None);
    }

    #[test]
    fn rejects_public_and_mixed_dns_ips() {
        let lan = "192.168.31.10".parse().expect("ip");
        let link_local = "169.254.10.20".parse().expect("ip");
        let public = "203.0.113.10".parse().expect("ip");
        let mapped_public = "::ffff:203.0.113.10".parse().expect("ip");
        let loopback = "127.0.0.1".parse().expect("ip");

        assert_eq!(
            validate_resolved_ips("printer.local", &[lan]).expect("lan"),
            lan
        );
        assert_eq!(
            validate_resolved_ips("printer.local", &[link_local]).expect("ll"),
            link_local
        );
        assert!(validate_resolved_ips("example.test", &[public]).is_err());
        assert!(validate_resolved_ips("mapped.test", &[mapped_public]).is_err());
        assert!(validate_resolved_ips("loopback.test", &[loopback]).is_err());
        assert!(validate_resolved_ips("mixed.local", &[lan, public]).is_err());
    }

    #[test]
    fn identity_mismatch_masks_serials() {
        let identity = BambuTlsIdentity {
            serial: Some("DUMMY_CERT_SERIAL".to_owned()),
            fingerprint_sha256: "ab".repeat(32),
        };
        let err = verify_identity_against_expectations(
            &identity,
            "192.168.1.10".parse().expect("ip"),
            8883,
            "DUMMY_CONFIG_SERIAL",
            None,
        )
        .expect_err("must reject mismatch");
        let text = err.to_string();
        assert!(text.contains("DUMM...RIAL"));
        assert!(!text.contains("DUMMY_CERT_SERIAL"));
        assert!(!text.contains("DUMMY_CONFIG_SERIAL"));
    }
}
