//! Configuration schema and atomic TOML persistence compatible with `[printer]` and `[[printers]]`.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DEFAULT_MQTT_PORT: u16 = 8883;
pub const DEFAULT_CONFIG_FILENAME: &str = "slime-bed-cal.toml";

/// Configuration errors with sanitized messages that never leak stored credentials.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("config {path} failed: {reason}")]
    File { path: PathBuf, reason: String },

    #[error("printer config failed: {0}")]
    Selection(String),
}

/// On-disk printer entry compatible with both `[printer]` and `[[printers]]` TOML sections.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrinterFileConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qos: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_report: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insecure_tls: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls_fingerprint: Option<String>,
}

impl PrinterFileConfig {
    fn normalized(mut self) -> Result<Self, String> {
        self.id = clean_opt(self.id);
        self.name = clean_opt(self.name);
        self.host = clean_opt(self.host);
        self.serial = clean_opt(self.serial);
        self.access_code = clean_opt(self.access_code);
        self.tls_fingerprint = clean_opt(self.tls_fingerprint);
        if let Some(port) = self.port
            && port == 0
        {
            return Err("MQTT port must be between 1 and 65535".to_owned());
        }
        if let Some(qos) = self.qos
            && qos > 1
        {
            return Err("MQTT qos must be 0 or 1".to_owned());
        }
        Ok(self)
    }

    #[must_use]
    pub fn has_values(&self) -> bool {
        self.host.is_some()
            || self.serial.is_some()
            || self.access_code.is_some()
            || self.port.is_some()
            || self.qos.is_some()
            || self.raw_report.is_some()
            || self.insecure_tls.is_some()
            || self.tls_fingerprint.is_some()
    }

    #[must_use]
    pub fn selectors(&self) -> Vec<&str> {
        let mut out = Vec::with_capacity(2);
        if let Some(id) = self.id.as_deref().filter(|s| !s.is_empty()) {
            out.push(id);
        }
        if let Some(name) = self.name.as_deref().filter(|s| !s.is_empty())
            && !out.contains(&name)
        {
            out.push(name);
        }
        out
    }

    #[must_use]
    pub fn display_label(&self) -> String {
        let selectors = self.selectors();
        if selectors.is_empty() {
            "<unnamed>".to_owned()
        } else {
            selectors.join("/")
        }
    }
}

/// Top-level TOML configuration file structure.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printer: Option<PrinterFileConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub printers: Vec<PrinterFileConfig>,
}

impl AppConfig {
    /// Returns all configured printers, including any legacy `[printer]` entry first.
    #[must_use]
    pub fn configured_printers(&self) -> Vec<&PrinterFileConfig> {
        let mut all = Vec::with_capacity(self.printers.len() + 1);
        if let Some(legacy) = &self.printer
            && (legacy.has_values() || !legacy.selectors().is_empty())
        {
            all.push(legacy);
        }
        all.extend(self.printers.iter());
        all
    }
}

/// Public printer representation returned to UI and HTTP clients.
///
/// Structurally omits `access_code` and full `serial` so credentials cannot leak across boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterView {
    pub selector: String,
    pub id: Option<String>,
    pub name: Option<String>,
    pub host: Option<String>,
    pub masked_serial: Option<String>,
    pub port: u16,
    pub has_access_code: bool,
    pub verify_tls: bool,
    pub tls_fingerprint: Option<String>,
}

/// Request payload for creating or updating a printer entry from UI or HTTP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterSaveRequest {
    pub existing_selector: Option<String>,
    pub id: Option<String>,
    pub name: Option<String>,
    pub host: Option<String>,
    pub serial: Option<String>,
    pub access_code: Option<String>,
    #[serde(default = "default_mqtt_port")]
    pub port: u16,
    #[serde(default)]
    pub verify_tls: bool,
    pub tls_fingerprint: Option<String>,
}

const fn default_mqtt_port() -> u16 {
    DEFAULT_MQTT_PORT
}

/// CLI or environment overrides merged on top of a configured printer entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrinterOverrides {
    pub printer_selector: Option<String>,
    pub host: Option<String>,
    pub serial: Option<String>,
    pub access_code: Option<String>,
    pub port: Option<u16>,
    pub qos: Option<u8>,
    pub raw_report: Option<bool>,
    pub insecure_tls: Option<bool>,
    pub tls_fingerprint: Option<String>,
}

/// Resolved runtime printer connection settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrinterRuntimeConfig {
    pub host: Option<String>,
    pub serial: Option<String>,
    pub access_code: Option<String>,
    pub port: u16,
    pub qos: u8,
    pub raw_report: bool,
    pub insecure_tls: bool,
    pub tls_fingerprint: Option<String>,
}

/// Resolves the default configuration file path: explicit override, local cwd file, or OS config dir.
#[must_use]
pub fn resolve_default_config_path(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(path) = explicit {
        return path;
    }
    if let Ok(env_path) = std::env::var("SLIME_BED_CAL_CONFIG") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let cwd_candidate = PathBuf::from(DEFAULT_CONFIG_FILENAME);
    if cwd_candidate.exists() {
        return cwd_candidate;
    }
    if let Some(base) = dirs::config_dir() {
        return base
            .join("slimenrf-bed-calibrator")
            .join(DEFAULT_CONFIG_FILENAME);
    }
    cwd_candidate
}

/// Loads `AppConfig` from disk. When `explicit` is false, a missing file yields an empty config.
///
/// Parse failures intentionally avoid quoting raw TOML text so access codes cannot leak in errors.
pub fn load_app_config(path: &Path, explicit: bool) -> Result<AppConfig, ConfigError> {
    if !path.exists() {
        if explicit {
            return Err(ConfigError::File {
                path: path.to_path_buf(),
                reason: "file does not exist".to_owned(),
            });
        }
        return Ok(AppConfig::default());
    }
    let content = fs::read_to_string(path).map_err(|err| ConfigError::File {
        path: path.to_path_buf(),
        reason: err.to_string(),
    })?;
    let parsed: AppConfig = toml::from_str(&content).map_err(|_| ConfigError::File {
        path: path.to_path_buf(),
        reason: "configuration values do not match the expected schema".to_owned(),
    })?;
    let printer = match parsed.printer {
        Some(p) => Some(p.normalized().map_err(|reason| ConfigError::File {
            path: path.to_path_buf(),
            reason,
        })?),
        None => None,
    };
    let mut printers = Vec::with_capacity(parsed.printers.len());
    for entry in parsed.printers {
        printers.push(entry.normalized().map_err(|reason| ConfigError::File {
            path: path.to_path_buf(),
            reason,
        })?);
    }
    Ok(AppConfig { printer, printers })
}

/// Atomically writes `AppConfig` to disk and applies `0o600` permissions on Unix.
pub fn save_app_config(path: &Path, config: &AppConfig) -> Result<(), ConfigError> {
    let serialized = toml::to_string_pretty(config).map_err(|err| ConfigError::File {
        path: path.to_path_buf(),
        reason: err.to_string(),
    })?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|err| ConfigError::File {
        path: path.to_path_buf(),
        reason: err.to_string(),
    })?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".slime-bed-cal.").suffix(".tmp");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o600));
    }
    let mut tmp = builder
        .tempfile_in(parent)
        .map_err(|err| ConfigError::File {
            path: path.to_path_buf(),
            reason: err.to_string(),
        })?;
    tmp.write_all(serialized.as_bytes())
        .map_err(|err| ConfigError::File {
            path: path.to_path_buf(),
            reason: err.to_string(),
        })?;
    tmp.as_file().sync_all().map_err(|err| ConfigError::File {
        path: path.to_path_buf(),
        reason: err.to_string(),
    })?;
    tmp.persist(path).map_err(|err| ConfigError::File {
        path: path.to_path_buf(),
        reason: err.error.to_string(),
    })?;
    Ok(())
}

/// Merges explicit overrides over the selected TOML printer and runtime defaults.
pub fn merge_printer_config(
    overrides: &PrinterOverrides,
    config: &AppConfig,
) -> Result<PrinterRuntimeConfig, ConfigError> {
    let selected = select_printer(overrides.printer_selector.as_deref(), config)?;
    Ok(PrinterRuntimeConfig {
        host: pick_text(
            overrides.host.as_deref(),
            selected.and_then(|p| p.host.as_deref()),
        ),
        serial: pick_text(
            overrides.serial.as_deref(),
            selected.and_then(|p| p.serial.as_deref()),
        ),
        access_code: pick_text(
            overrides.access_code.as_deref(),
            selected.and_then(|p| p.access_code.as_deref()),
        ),
        port: overrides
            .port
            .or_else(|| selected.and_then(|p| p.port))
            .unwrap_or(DEFAULT_MQTT_PORT),
        qos: overrides
            .qos
            .or_else(|| selected.and_then(|p| p.qos))
            .unwrap_or(0),
        raw_report: overrides
            .raw_report
            .or_else(|| selected.and_then(|p| p.raw_report))
            .unwrap_or(false),
        insecure_tls: overrides
            .insecure_tls
            .or_else(|| selected.and_then(|p| p.insecure_tls))
            .unwrap_or(true),
        tls_fingerprint: pick_text(
            overrides.tls_fingerprint.as_deref(),
            selected.and_then(|p| p.tls_fingerprint.as_deref()),
        ),
    })
}

fn entry_fallback_selector(index: usize) -> String {
    format!("printer-{}", index + 1)
}

fn entry_matches_selector(index: usize, printer: &PrinterFileConfig, selector: &str) -> bool {
    let explicit = printer.selectors();
    if explicit.is_empty() {
        entry_fallback_selector(index) == selector
    } else {
        explicit.contains(&selector)
    }
}

/// Produces credential-free `PrinterView` entries for UI and API responses.
#[must_use]
pub fn printer_views(config: &AppConfig) -> Vec<PrinterView> {
    config
        .configured_printers()
        .into_iter()
        .enumerate()
        .map(|(index, printer)| {
            let selector = printer
                .id
                .clone()
                .or_else(|| printer.name.clone())
                .unwrap_or_else(|| entry_fallback_selector(index));
            PrinterView {
                selector,
                id: printer.id.clone(),
                name: printer.name.clone(),
                host: printer.host.clone(),
                masked_serial: printer.serial.as_deref().map(crate::masking::mask_serial),
                port: printer.port.unwrap_or(DEFAULT_MQTT_PORT),
                has_access_code: printer
                    .access_code
                    .as_deref()
                    .is_some_and(|code| !code.is_empty()),
                verify_tls: printer.insecure_tls == Some(false),
                tls_fingerprint: printer.tls_fingerprint.clone(),
            }
        })
        .collect()
}

/// Inserts or updates a printer entry, preserving existing `access_code` and `serial` when omitted.
pub fn upsert_printer(
    config: &AppConfig,
    request: &PrinterSaveRequest,
) -> Result<AppConfig, ConfigError> {
    if request.port == 0 {
        return Err(ConfigError::Selection(
            "MQTT port must be between 1 and 65535".to_owned(),
        ));
    }
    let id = clean_opt(request.id.clone());
    let name = clean_opt(request.name.clone());
    if id.is_none() && name.is_none() {
        return Err(ConfigError::Selection(
            "a printer id or name is required".to_owned(),
        ));
    }

    let mut printers: Vec<PrinterFileConfig> =
        config.configured_printers().into_iter().cloned().collect();

    let existing_selector = clean_opt(request.existing_selector.clone());
    let existing_idx = if let Some(sel) = existing_selector.as_deref() {
        let matches: Vec<usize> = printers
            .iter()
            .enumerate()
            .filter_map(|(i, p)| entry_matches_selector(i, p, sel).then_some(i))
            .collect();
        match matches.as_slice() {
            [idx] => Some(*idx),
            [] => {
                return Err(ConfigError::Selection(format!(
                    "printer '{sel}' was not found"
                )));
            }
            _ => {
                return Err(ConfigError::Selection(format!(
                    "printer selector '{sel}' matches multiple configured printers"
                )));
            }
        }
    } else {
        None
    };

    let existing = existing_idx.map(|idx| &printers[idx]);
    let secret = clean_opt(request.access_code.clone())
        .or_else(|| existing.and_then(|p| p.access_code.clone()));
    let serial =
        clean_opt(request.serial.clone()).or_else(|| existing.and_then(|p| p.serial.clone()));

    let updated = PrinterFileConfig {
        id,
        name,
        host: clean_opt(request.host.clone()),
        serial,
        access_code: secret,
        port: Some(request.port),
        qos: existing.and_then(|p| p.qos),
        raw_report: existing.and_then(|p| p.raw_report),
        insecure_tls: Some(!request.verify_tls),
        tls_fingerprint: clean_opt(request.tls_fingerprint.clone()),
    };

    if let Some(idx) = existing_idx {
        printers[idx] = updated;
    } else {
        printers.push(updated);
    }

    ensure_unique_selectors(&printers)?;
    Ok(AppConfig {
        printer: None,
        printers,
    })
}

/// Removes one configured printer matching `selector`.
pub fn remove_printer(config: &AppConfig, selector: &str) -> Result<AppConfig, ConfigError> {
    let selector = selector.trim();
    if selector.is_empty() {
        return Err(ConfigError::Selection(
            "a printer selector is required".to_owned(),
        ));
    }
    let printers: Vec<PrinterFileConfig> =
        config.configured_printers().into_iter().cloned().collect();
    let total = printers.len();
    let remaining: Vec<PrinterFileConfig> = printers
        .into_iter()
        .enumerate()
        .filter(|(i, p)| !entry_matches_selector(*i, p, selector))
        .map(|(_, p)| p)
        .collect();
    if remaining.len() == total {
        return Err(ConfigError::Selection(format!(
            "printer '{selector}' was not found"
        )));
    }
    if remaining.len() + 1 < total {
        return Err(ConfigError::Selection(format!(
            "printer selector '{selector}' matches multiple configured printers"
        )));
    }
    Ok(AppConfig {
        printer: None,
        printers: remaining,
    })
}

fn select_printer<'a>(
    selector: Option<&str>,
    config: &'a AppConfig,
) -> Result<Option<&'a PrinterFileConfig>, ConfigError> {
    let selector = selector.map(str::trim).filter(|s| !s.is_empty());
    let all = config.configured_printers();
    if let Some(sel) = selector {
        let matches: Vec<&PrinterFileConfig> = all
            .iter()
            .enumerate()
            .filter(|(i, p)| entry_matches_selector(*i, p, sel))
            .map(|(_, p)| *p)
            .collect();
        return match matches.as_slice() {
            [only] => Ok(Some(*only)),
            [] => {
                let choices = all
                    .iter()
                    .map(|p| p.display_label())
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(ConfigError::Selection(format!(
                    "printer '{sel}' was not found; available printers: {}",
                    if choices.is_empty() { "none" } else { &choices }
                )))
            }
            _ => Err(ConfigError::Selection(format!(
                "printer selector '{sel}' matches multiple configured printers"
            ))),
        };
    }
    match all.as_slice() {
        [] => Ok(None),
        [only] => Ok(Some(*only)),
        _ => {
            let choices = all
                .iter()
                .map(|p| p.display_label())
                .collect::<Vec<_>>()
                .join(", ");
            Err(ConfigError::Selection(format!(
                "multiple printers configured ({choices}); pass --printer-id or select a printer"
            )))
        }
    }
}

fn ensure_unique_selectors(printers: &[PrinterFileConfig]) -> Result<(), ConfigError> {
    let mut seen = BTreeSet::new();
    for printer in printers {
        for sel in printer.selectors() {
            if !seen.insert(sel.to_owned()) {
                return Err(ConfigError::Selection(format!(
                    "printer selector '{sel}' is already configured"
                )));
            }
        }
    }
    Ok(())
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn pick_text(override_val: Option<&str>, file_val: Option<&str>) -> Option<String> {
    override_val
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| file_val.map(str::trim).filter(|s| !s.is_empty()))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_legacy_single_printer_and_multi_printer_toml() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("slime-bed-cal.toml");
        fs::write(
            &path,
            r#"
[[printers]]
id = "left"
name = "Left Bambu"
host = "192.168.1.123"
access_code = "SECRET_A"

[[printers]]
id = "right"
name = "Right Bambu"
host = "192.168.1.124"
serial = "0309AA000000123"
access_code = "SECRET_B"
"#,
        )
        .expect("write");

        let cfg = load_app_config(&path, true).expect("load");
        let views = printer_views(&cfg);
        assert_eq!(views.len(), 2);
        assert!(views[0].has_access_code);
        assert_eq!(views[1].masked_serial.as_deref(), Some("0309...0123"));

        let merged = merge_printer_config(
            &PrinterOverrides {
                printer_selector: Some("Right Bambu".to_owned()),
                ..Default::default()
            },
            &cfg,
        )
        .expect("merge");
        assert_eq!(merged.host.as_deref(), Some("192.168.1.124"));
        assert_eq!(merged.access_code.as_deref(), Some("SECRET_B"));
        assert!(merged.insecure_tls);
    }

    #[test]
    fn malformed_config_error_never_leaks_access_code() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("bad.toml");
        fs::write(
            &path,
            "[[printers]]\nid = \"p1\"\naccess_code = [\"SUPER_SECRET_12345\"]\n",
        )
        .expect("write");

        let err = load_app_config(&path, true).expect_err("must fail");
        assert!(!err.to_string().contains("SUPER_SECRET_12345"));
    }

    #[test]
    fn upsert_preserves_existing_access_code_when_blank() {
        let cfg = AppConfig {
            printer: None,
            printers: vec![PrinterFileConfig {
                id: Some("p1".to_owned()),
                name: Some("Bambu".to_owned()),
                host: Some("192.168.1.10".to_owned()),
                serial: Some("0309AA000000123".to_owned()),
                access_code: Some("KEEP_ME".to_owned()),
                port: Some(8883),
                ..Default::default()
            }],
        };
        let next = upsert_printer(
            &cfg,
            &PrinterSaveRequest {
                existing_selector: Some("p1".to_owned()),
                id: Some("p1".to_owned()),
                name: Some("Bambu Updated".to_owned()),
                host: Some("192.168.1.11".to_owned()),
                serial: None,
                access_code: None,
                port: 8883,
                verify_tls: false,
                tls_fingerprint: None,
            },
        )
        .expect("upsert");

        assert_eq!(next.printers[0].access_code.as_deref(), Some("KEEP_ME"));
        assert_eq!(next.printers[0].serial.as_deref(), Some("0309AA000000123"));
        assert_eq!(next.printers[0].name.as_deref(), Some("Bambu Updated"));
    }

    #[test]
    fn unnamed_legacy_printer_works_with_generated_selector() {
        let cfg = AppConfig {
            printer: Some(PrinterFileConfig {
                host: Some("192.168.1.55".to_owned()),
                access_code: Some("LEGACY_KEY".to_owned()),
                ..Default::default()
            }),
            printers: Vec::new(),
        };
        let views = printer_views(&cfg);
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].selector, "printer-1");

        let merged = merge_printer_config(
            &PrinterOverrides {
                printer_selector: Some("printer-1".to_owned()),
                ..Default::default()
            },
            &cfg,
        )
        .expect("select legacy printer-1");
        assert_eq!(merged.host.as_deref(), Some("192.168.1.55"));

        let removed = remove_printer(&cfg, "printer-1").expect("remove legacy printer-1");
        assert!(removed.printers.is_empty());
    }
}
