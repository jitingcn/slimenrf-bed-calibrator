//! Redaction helpers keeping device serials, paths, fingerprints, and credentials out of logs and UI output.

/// Masks a device serial number so logs remain diagnostic without leaking raw identifiers.
#[must_use]
pub fn mask_serial(serial: &str) -> String {
    let trimmed = serial.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return "*".repeat(chars.len());
    }
    if chars.len() <= 8 {
        let head: String = chars[..2].iter().collect();
        let tail: String = chars[chars.len() - 2..].iter().collect();
        return format!("{head}...{tail}");
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}...{tail}")
}

/// Masks a SHA-256 hex certificate fingerprint for logs and status summaries.
#[must_use]
pub fn mask_fingerprint(fp: &str) -> String {
    let normalized = normalize_fingerprint(fp);
    if normalized.len() <= 16 {
        return "*".repeat(normalized.len());
    }
    format!(
        "{}...{}",
        &normalized[..8],
        &normalized[normalized.len() - 8..]
    )
}

/// Normalizes a SHA-256 hex fingerprint by trimming whitespace, lowercasing, and removing colons.
#[must_use]
pub fn normalize_fingerprint(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| *c != ':' && !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Masks any embedded receiver serial number inside a platform HID path string.
#[must_use]
pub fn mask_hid_path(path: &str, serial: &str) -> String {
    let trimmed = serial.trim();
    if trimmed.is_empty() {
        return path.to_owned();
    }
    path.replace(trimmed, &mask_serial(trimmed))
}

/// Masks the last two octets of an IPv4 address or trailing segments of an IPv6 address for logs.
#[must_use]
pub fn mask_host(host: &str) -> String {
    let trimmed = host.trim();
    if let Ok(ip) = trimmed.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                let [a, b, _, _] = v4.octets();
                format!("{a}.{b}.*.*")
            }
            std::net::IpAddr::V6(v6) => {
                let segs = v6.segments();
                format!("{:x}:{:x}::*", segs[0], segs[1])
            }
        };
    }
    trimmed.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_serial_preserves_short_bounds_and_hides_middle() {
        assert_eq!(mask_serial("1234"), "****");
        assert_eq!(mask_serial("123456"), "12...56");
        assert_eq!(mask_serial("0309AA000000123"), "0309...0123");
        assert_eq!(mask_serial("RECEIVERSECRET123"), "RECE...T123");
    }

    #[test]
    fn mask_hid_path_replaces_embedded_serial() {
        let masked = mask_hid_path("usb://receiver/RECEIVERSECRET123/0", "RECEIVERSECRET123");
        assert!(!masked.contains("RECEIVERSECRET123"));
        assert!(masked.contains("RECE...T123"));
    }

    #[test]
    fn normalize_fingerprint_strips_colons_and_lowercases() {
        assert_eq!(normalize_fingerprint("AB:CD:ef"), "abcdef");
    }
}
