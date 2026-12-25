//! Bambu Lab LAN printer discovery, TLS/LAN security validation, and async MQTT control.

pub mod discovery;
pub mod mqtt;
pub mod security;

pub use discovery::{
    DiscoveredPrinter, DiscoveryError, discover_printers_lan, discover_serial_for_host,
};
pub use mqtt::{
    BambuBedClient, BambuMqttError, BambuSettings, BedControl, BedReport, MAX_BED_TEMP_C,
    MIN_BED_TEMP_C, safe_bed_gcode,
};
pub use security::{
    BambuTargetError, BambuTlsIdentity, bambu_serial_from_der_cert, is_lan_ip,
    read_bambu_identity_from_tls, validate_self_signed_bambu_target,
};
