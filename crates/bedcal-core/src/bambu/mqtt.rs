//! Async Bambu Lab LAN MQTT client with live `bed_temper` watch channel and guaranteed heat-off cleanup.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rumqttc::{AsyncClient, Event, Incoming, MqttOptions, QoS, TlsConfiguration, Transport};
use serde_json::{Value, json};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::bambu::security::{build_bambu_tls_config, validate_self_signed_bambu_target};
use crate::masking::{mask_host, mask_serial};

pub const MIN_BED_TEMP_C: i32 = 0;
pub const MAX_BED_TEMP_C: i32 = 120;

/// MQTT transport and protocol failures.
#[derive(Debug, Error)]
#[error("{action} failed: {reason}")]
pub struct BambuMqttError {
    pub action: String,
    pub reason: String,
}

/// Live printer report state extracted from Bambu `device/<serial>/report` messages.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BedReport {
    pub bed_temper: Option<f64>,
    pub bed_temper_at: Option<Instant>,
    pub bed_target_temper: Option<f64>,
    pub bed_target_at: Option<Instant>,
    pub nozzle_temper: Option<f64>,
    pub nozzle_target_temper: Option<f64>,
    pub gcode_state: Option<String>,
    pub updated_at: Option<Instant>,
}

impl BedReport {
    /// Returns measured `bed_temper` only when refreshed within `max_age`.
    #[must_use]
    pub fn fresh_bed_temper(&self, max_age: Duration) -> Option<f64> {
        let updated = self.bed_temper_at?;
        (updated.elapsed() <= max_age)
            .then_some(self.bed_temper)
            .flatten()
    }
}

/// Connection configuration for a Bambu LAN MQTT printer.
#[derive(Debug, Clone)]
pub struct BambuSettings {
    pub host: String,
    pub serial: String,
    pub access_code: String,
    pub port: u16,
    pub qos: u8,
    pub dry_run: bool,
    pub raw_report: bool,
    pub insecure_tls: bool,
    pub tls_fingerprint: Option<String>,
}

/// Trait abstracting real Bambu MQTT control from simulated/fake beds in tests and Simulation mode.
pub trait BedControl: Send {
    fn connect(&mut self) -> impl std::future::Future<Output = Result<(), BambuMqttError>> + Send;
    fn set_nozzle(
        &mut self,
        temp_c: i32,
    ) -> impl std::future::Future<Output = Result<(), BambuMqttError>> + Send;
    fn set_bed(
        &mut self,
        temp_c: i32,
    ) -> impl std::future::Future<Output = Result<(), BambuMqttError>> + Send;
    fn request_status(
        &mut self,
    ) -> impl std::future::Future<Output = Result<(), BambuMqttError>> + Send;
    fn latest_report(&self) -> BedReport;
    fn turn_off_heat(
        &mut self,
    ) -> impl std::future::Future<Output = Result<bool, BambuMqttError>> + Send;
    fn close(&mut self) -> impl std::future::Future<Output = ()> + Send;
}

/// Builds a range-checked Bambu heat-bed G-code line (`M140 S<temp>`).
pub fn safe_bed_gcode(temp_c: i32) -> Result<String, BambuMqttError> {
    if !(MIN_BED_TEMP_C..=MAX_BED_TEMP_C).contains(&temp_c) {
        return Err(BambuMqttError {
            action: "set bed".to_owned(),
            reason: format!(
                "temperature {temp_c}C is outside safe range {MIN_BED_TEMP_C}..{MAX_BED_TEMP_C}C"
            ),
        });
    }
    Ok(format!("M140 S{temp_c}"))
}

/// Parses a Bambu JSON report value into a floating-point temperature, rejecting booleans.
#[must_use]
pub fn parse_report_temp(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(n) => n.as_f64().filter(|v| v.is_finite()),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
        _ => None,
    }
}

/// Extracts live bed/nozzle fields incrementally from a raw Bambu MQTT `report` JSON payload.
pub fn apply_report_json(raw: &[u8], report: &mut BedReport) -> Option<Value> {
    let parsed: Value = serde_json::from_slice(raw).ok()?;
    let print = parsed.get("print")?.as_object()?;
    let now = Instant::now();
    if let Some(v) = parse_report_temp(print.get("bed_temper")) {
        report.bed_temper = Some(v);
        report.bed_temper_at = Some(now);
    }
    if let Some(v) = parse_report_temp(print.get("bed_target_temper")) {
        report.bed_target_temper = Some(v);
        report.bed_target_at = Some(now);
    }
    if let Some(v) = parse_report_temp(print.get("nozzle_temper")) {
        report.nozzle_temper = Some(v);
    }
    if let Some(v) = parse_report_temp(print.get("nozzle_target_temper")) {
        report.nozzle_target_temper = Some(v);
    }
    if let Some(s) = print.get("gcode_state").and_then(Value::as_str) {
        report.gcode_state = Some(s.to_owned());
    }
    report.updated_at = Some(now);

    let mut summary = serde_json::Map::new();
    for key in [
        "command",
        "gcode_state",
        "bed_temper",
        "bed_target_temper",
        "nozzle_temper",
        "nozzle_target_temper",
    ] {
        if let Some(val) = print.get(key) {
            summary.insert(key.to_owned(), val.clone());
        }
    }
    Some(Value::Object(summary))
}

fn sequence_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos().to_string())
        .unwrap_or_else(|_| "0".to_owned())
}

/// Live Bambu Lab LAN MQTT bed controller.
pub struct BambuBedClient {
    settings: BambuSettings,
    log_tx: mpsc::UnboundedSender<String>,
    report_tx: watch::Sender<BedReport>,
    report_rx: watch::Receiver<BedReport>,
    connected: Arc<AtomicBool>,
    client: Option<AsyncClient>,
    loop_task: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for BambuBedClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BambuBedClient")
            .field("serial", &mask_serial(&self.settings.serial))
            .field("port", &self.settings.port)
            .field("dry_run", &self.settings.dry_run)
            .finish_non_exhaustive()
    }
}

impl BambuBedClient {
    #[must_use]
    pub fn new(settings: BambuSettings, log_tx: mpsc::UnboundedSender<String>) -> Self {
        let (report_tx, report_rx) = watch::channel(BedReport::default());
        Self {
            settings,
            log_tx,
            report_tx,
            report_rx,
            connected: Arc::new(AtomicBool::new(false)),
            client: None,
            loop_task: None,
        }
    }

    fn log(&self, line: impl Into<String>) {
        let _ = self.log_tx.send(line.into());
    }

    fn request_topic(&self) -> String {
        format!("device/{}/request", self.settings.serial)
    }

    fn report_topic(&self) -> String {
        format!("device/{}/report", self.settings.serial)
    }

    fn masked_request_topic(&self) -> String {
        format!("device/{}/request", mask_serial(&self.settings.serial))
    }

    fn masked_report_topic(&self) -> String {
        format!("device/{}/report", mask_serial(&self.settings.serial))
    }

    async fn publish_json_with_qos(
        &mut self,
        payload: Value,
        qos: QoS,
    ) -> Result<(), BambuMqttError> {
        let text = payload.to_string();
        self.log(format!("PUB {} {text}", self.masked_request_topic()));
        if self.settings.dry_run {
            return Ok(());
        }
        let client = self.client.as_ref().ok_or_else(|| BambuMqttError {
            action: "publish".to_owned(),
            reason: "client is not connected".to_owned(),
        })?;
        tokio::time::timeout(
            Duration::from_secs(10),
            client.publish(self.request_topic(), qos, false, text),
        )
        .await
        .map_err(|_| BambuMqttError {
            action: "publish".to_owned(),
            reason: "timed out queuing MQTT command".to_owned(),
        })?
        .map_err(|err| BambuMqttError {
            action: "publish".to_owned(),
            reason: err.to_string(),
        })
    }

    async fn publish_json(&mut self, payload: Value) -> Result<(), BambuMqttError> {
        let qos = if self.settings.qos == 1 {
            QoS::AtLeastOnce
        } else {
            QoS::AtMostOnce
        };
        self.publish_json_with_qos(payload, qos).await
    }
}

impl BedControl for BambuBedClient {
    async fn connect(&mut self) -> Result<(), BambuMqttError> {
        if self.settings.dry_run {
            self.log(format!("DRY CONNECT {}", mask_host(&self.settings.host)));
            return Ok(());
        }
        // Always validate LAN-only destination even when CA verification is enabled.
        let connect_host = if self.settings.insecure_tls {
            let (pinned_ip, _) = validate_self_signed_bambu_target(
                &self.settings.host,
                self.settings.port,
                &self.settings.serial,
                self.settings.tls_fingerprint.as_deref(),
                Duration::from_secs(8),
            )
            .await
            .map_err(|err| BambuMqttError {
                action: "connect".to_owned(),
                reason: err.to_string(),
            })?;
            pinned_ip.to_string()
        } else {
            let pinned_ip = crate::bambu::security::resolve_and_validate_lan_ip(
                &self.settings.host,
            )
            .map_err(|err| BambuMqttError {
                action: "connect".to_owned(),
                reason: err.to_string(),
            })?;
            // Pin resolved IP directly to eliminate DNS-rebinding TOCTOU.
            pinned_ip.to_string()
        };

        let tls_cfg = build_bambu_tls_config(
            self.settings.serial.clone(),
            self.settings.tls_fingerprint.clone(),
            self.settings.insecure_tls,
        )
        .map_err(|err| BambuMqttError {
            action: "connect".to_owned(),
            reason: err.to_string(),
        })?;

        let client_id = format!(
            "slimenrf-bed-cal-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        );
        let mut opts = MqttOptions::new(client_id, &connect_host, self.settings.port);
        opts.set_credentials("bblp", &self.settings.access_code);
        opts.set_keep_alive(Duration::from_secs(30));
        opts.set_max_packet_size(256 * 1024, 64 * 1024);
        opts.set_transport(Transport::Tls(TlsConfiguration::Rustls(tls_cfg)));

        self.log(format!(
            "CONNECT {}:{}",
            mask_host(&connect_host),
            self.settings.port
        ));

        let (client, mut eventloop) = AsyncClient::new(opts, 32);
        let (init_tx, init_rx) = oneshot::channel::<Result<(), String>>();
        let mut init_tx = Some(init_tx);

        let report_topic = self.report_topic();
        let masked_report = self.masked_report_topic();
        let raw_report = self.settings.raw_report;
        let log_tx = self.log_tx.clone();
        let report_tx = self.report_tx.clone();
        let connected_flag = Arc::clone(&self.connected);
        connected_flag.store(false, Ordering::Release);
        let sub_client = client.clone();

        let task = tokio::spawn(async move {
            let mut has_connected = false;
            loop {
                match eventloop.poll().await {
                    Ok(Event::Incoming(Incoming::ConnAck(ack))) => {
                        let _ = log_tx.send(format!("CONNACK {:?}", ack.code));
                        if ack.code == rumqttc::ConnectReturnCode::Success {
                            connected_flag.store(true, Ordering::Release);
                            // Never `.await` subscribe inside `eventloop.poll()`; doing so deadlocks
                            // if the 32-slot outbound request channel is full after a disconnect.
                            if sub_client
                                .try_subscribe(&report_topic, QoS::AtMostOnce)
                                .is_err()
                            {
                                let sc = sub_client.clone();
                                let topic = report_topic.clone();
                                tokio::spawn(async move {
                                    let _ = sc.subscribe(&topic, QoS::AtMostOnce).await;
                                });
                            }
                            let _ = log_tx.send(format!("SUB {masked_report}"));
                            has_connected = true;
                            if let Some(tx) = init_tx.take() {
                                let _ = tx.send(Ok(()));
                            }
                        } else {
                            connected_flag.store(false, Ordering::Release);
                            if let Some(tx) = init_tx.take() {
                                let _ =
                                    tx.send(Err(format!("MQTT CONNACK rejected: {:?}", ack.code)));
                            }
                        }
                    }
                    Ok(Event::Incoming(Incoming::Publish(publish))) => {
                        let mut next = report_tx.borrow().clone();
                        if let Some(summary) = apply_report_json(&publish.payload, &mut next) {
                            let _ = report_tx.send(next);
                            if raw_report {
                                let raw = String::from_utf8_lossy(&publish.payload);
                                let _ = log_tx.send(format!("REPORT {raw}"));
                            } else {
                                let _ = log_tx.send(format!("REPORT {summary}"));
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(err) => {
                        connected_flag.store(false, Ordering::Release);
                        let _ = log_tx.send(format!("MQTT event loop error: {err}"));
                        if !has_connected {
                            if let Some(tx) = init_tx.take() {
                                let _ = tx.send(Err(err.to_string()));
                            }
                            break;
                        }
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                }
            }
        });

        self.client = Some(client);
        self.loop_task = Some(task);

        match tokio::time::timeout(Duration::from_secs(15), init_rx).await {
            Ok(Ok(Ok(()))) => Ok(()),
            Ok(Ok(Err(reason))) => {
                self.close().await;
                Err(BambuMqttError {
                    action: "connect".to_owned(),
                    reason,
                })
            }
            Ok(Err(_)) => {
                self.close().await;
                Err(BambuMqttError {
                    action: "connect".to_owned(),
                    reason: "MQTT event loop terminated during connect".to_owned(),
                })
            }
            Err(_) => {
                self.close().await;
                Err(BambuMqttError {
                    action: "connect".to_owned(),
                    reason: "timed out waiting for MQTT CONNACK".to_owned(),
                })
            }
        }
    }

    async fn set_nozzle(&mut self, temp_c: i32) -> Result<(), BambuMqttError> {
        self.publish_json(json!({
            "print": {
                "command": "gcode_line",
                "param": format!("M104 S{temp_c}"),
                "sequence_id": sequence_id()
            }
        }))
        .await
    }

    async fn set_bed(&mut self, temp_c: i32) -> Result<(), BambuMqttError> {
        let gcode = safe_bed_gcode(temp_c)?;
        self.publish_json(json!({
            "print": {
                "command": "gcode_line",
                "param": gcode,
                "sequence_id": sequence_id()
            }
        }))
        .await
    }

    async fn request_status(&mut self) -> Result<(), BambuMqttError> {
        self.publish_json(json!({
            "pushing": {
                "sequence_id": sequence_id(),
                "command": "pushall"
            }
        }))
        .await
    }

    fn latest_report(&self) -> BedReport {
        self.report_rx.borrow().clone()
    }

    async fn turn_off_heat(&mut self) -> Result<bool, BambuMqttError> {
        if self.settings.dry_run {
            let _ = self.set_nozzle(0).await;
            let _ = self.set_bed(0).await;
            return Ok(true);
        }
        let needs_reconnect = self.client.is_none()
            || !self.connected.load(Ordering::Acquire)
            || self.loop_task.as_ref().is_some_and(JoinHandle::is_finished);
        if needs_reconnect {
            self.close().await;
            match tokio::time::timeout(Duration::from_secs(6), self.connect()).await {
                Ok(Ok(())) => {}
                Ok(Err(err)) => return Err(err),
                Err(_) => {
                    return Err(BambuMqttError {
                        action: "turn off heat".to_owned(),
                        reason: "reconnect for heat-off timed out".to_owned(),
                    });
                }
            }
        }
        // Capture `sent_at` BEFORE sending heat-off so fast LAN status reports are never missed.
        let sent_at = Instant::now();
        let mut failures = Vec::new();
        if let Err(err) = self
            .publish_json_with_qos(
                json!({
                    "print": {
                        "command": "gcode_line",
                        "param": "M104 S0",
                        "sequence_id": sequence_id()
                    }
                }),
                QoS::AtLeastOnce,
            )
            .await
        {
            failures.push(err.to_string());
        }
        if let Err(err) = self
            .publish_json_with_qos(
                json!({
                    "print": {
                        "command": "gcode_line",
                        "param": "M140 S0",
                        "sequence_id": sequence_id()
                    }
                }),
                QoS::AtLeastOnce,
            )
            .await
        {
            failures.push(err.to_string());
        }
        if !failures.is_empty() {
            return Err(BambuMqttError {
                action: "turn off heat".to_owned(),
                reason: failures.join("; "),
            });
        }
        let _ = self.request_status().await;
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut retried = false;
        while Instant::now() < deadline {
            let report = self.latest_report();
            if let (Some(target), Some(updated)) = (report.bed_target_temper, report.bed_target_at)
                && updated >= sent_at
                && target <= 0.5
            {
                return Ok(true);
            }
            if !retried && sent_at.elapsed() >= Duration::from_secs(2) {
                retried = true;
                let _ = self
                    .publish_json_with_qos(
                        json!({
                            "print": {
                                "command": "gcode_line",
                                "param": "M140 S0",
                                "sequence_id": sequence_id()
                            }
                        }),
                        QoS::AtLeastOnce,
                    )
                    .await;
                let _ = self.request_status().await;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Ok(false)
    }

    async fn close(&mut self) {
        self.connected.store(false, Ordering::Release);
        if let Some(client) = self.client.take() {
            let _ = tokio::time::timeout(Duration::from_secs(2), client.disconnect()).await;
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        if let Some(handle) = self.loop_task.take() {
            handle.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_bed_gcode_enforces_bounds() {
        assert_eq!(safe_bed_gcode(0).expect("0"), "M140 S0");
        assert_eq!(safe_bed_gcode(65).expect("65"), "M140 S65");
        assert!(safe_bed_gcode(-1).is_err());
        assert!(safe_bed_gcode(121).is_err());
    }

    #[test]
    fn parses_report_temp_and_ignores_booleans() {
        assert_eq!(parse_report_temp(Some(&json!(42.5))), Some(42.5));
        assert_eq!(parse_report_temp(Some(&json!("42.5"))), Some(42.5));
        assert_eq!(parse_report_temp(Some(&json!(true))), None);
    }

    #[test]
    fn incremental_report_merge_preserves_bed_temp_across_partial_diffs() {
        let mut report = BedReport::default();
        apply_report_json(
            br#"{"print":{"bed_temper":48.5,"bed_target_temper":50.0,"gcode_state":"IDLE"}}"#,
            &mut report,
        )
        .expect("initial");
        assert_eq!(report.bed_temper, Some(48.5));
        assert_eq!(report.bed_target_temper, Some(50.0));

        apply_report_json(br#"{"print":{"nozzle_temper":24.0}}"#, &mut report).expect("partial");
        assert_eq!(report.bed_temper, Some(48.5));
        assert_eq!(report.nozzle_temper, Some(24.0));
        assert!(report.fresh_bed_temper(Duration::from_secs(5)).is_some());
    }
}
