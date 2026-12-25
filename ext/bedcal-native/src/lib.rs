//! NSH native module bridging desktop TSX screens directly to `bedcal-core`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bedcal_core::config::{PrinterSaveRequest, resolve_default_config_path};
use bedcal_core::session::CalibratorEngine;
use bedcal_core::types::StartRunRequest;
use nsh_core::prelude::*;

/// Exports [`BedCalSession`] to desktop TSX screens under the `"bedcal-native"` specifier.
#[native_module("bedcal-native")]
fn native(registry: &mut Registry) {
    registry.class::<BedCalSession>();
}

/// Stateful native hardware controller bridging SlimeNRF HID/CDC and Bambu LAN MQTT to TSX.
#[class]
pub struct BedCalSession {
    engine: Arc<CalibratorEngine>,
    rt: Arc<tokio::runtime::Runtime>,
}

impl Drop for BedCalSession {
    fn drop(&mut self) {
        let _ = self.engine.stop();
        if tokio::runtime::Handle::try_current().is_err() {
            self.rt
                .block_on(self.engine.shutdown(Duration::from_secs(12)));
        }
    }
}

#[class]
impl BedCalSession {
    /// Creates a new calibrator session bound to the resolved configuration file path.
    pub fn new(config_path: Option<String>) -> Result<Self, String> {
        let explicit = config_path
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        let path = resolve_default_config_path(explicit);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("bedcal-tokio")
            .enable_all()
            .build()
            .map_err(|err| format!("failed to start async hardware runtime: {err}"))?;
        let engine = CalibratorEngine::new(path);
        Ok(Self {
            engine,
            rt: Arc::new(rt),
        })
    }

    /// Loads saved printers, default calibration parameters, local USB devices, and run state as JSON.
    pub async fn bootstrap(this: Instance<Self>) -> Result<String, String> {
        let engine = this.with(|s| Arc::clone(&s.engine));
        blocking(move || {
            let state = engine.bootstrap().map_err(|e| e.to_string())?;
            serde_json::to_string(&state).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Scans connected SlimeNRF USB HID receivers and serial CDC ports and returns JSON.
    pub async fn scan_devices(this: Instance<Self>) -> Result<String, String> {
        let engine = this.with(|s| Arc::clone(&s.engine));
        blocking(move || {
            let devices = engine.scan_local_devices();
            serde_json::to_string(&devices).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Lists configured printers without secrets as a JSON array.
    pub async fn list_printers(this: Instance<Self>) -> Result<String, String> {
        let engine = this.with(|s| Arc::clone(&s.engine));
        blocking(move || {
            let printers = engine.list_printers().map_err(|e| e.to_string())?;
            serde_json::to_string(&printers).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Creates or updates a printer entry from JSON and returns the updated printer list as JSON.
    pub async fn save_printer(
        this: Instance<Self>,
        request_json: String,
    ) -> Result<String, String> {
        let req: PrinterSaveRequest = serde_json::from_str(&request_json)
            .map_err(|e| format!("invalid printer payload: {e}"))?;
        let engine = this.with(|s| Arc::clone(&s.engine));
        blocking(move || {
            let printers = engine.save_printer(&req).map_err(|e| e.to_string())?;
            serde_json::to_string(&printers).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Removes the printer matching `selector` and returns the remaining printer list as JSON.
    pub async fn delete_printer(this: Instance<Self>, selector: String) -> Result<String, String> {
        let engine = this.with(|s| Arc::clone(&s.engine));
        blocking(move || {
            let printers = engine
                .delete_printer(&selector)
                .map_err(|e| e.to_string())?;
            serde_json::to_string(&printers).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Discovers Bambu Lab printers on local private networks via SSDP and TLS probing, returning JSON.
    pub async fn discover_lan_printers(this: Instance<Self>, port: u16) -> Result<String, String> {
        let (engine, rt) = this.with(|s| (Arc::clone(&s.engine), Arc::clone(&s.rt)));
        let scan_port = if port == 0 {
            bedcal_core::config::DEFAULT_MQTT_PORT
        } else {
            port
        };
        blocking(move || {
            let found = rt.block_on(engine.discover_lan_printers(scan_port));
            serde_json::to_string(&found).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Starts one exclusive hardware or simulation run from a JSON request and returns the initial snapshot JSON.
    pub async fn start_run(this: Instance<Self>, request_json: String) -> Result<String, String> {
        let req: StartRunRequest =
            serde_json::from_str(&request_json).map_err(|e| format!("invalid run request: {e}"))?;
        let (engine, rt) = this.with(|s| (Arc::clone(&s.engine), Arc::clone(&s.rt)));
        blocking(move || {
            let _guard = rt.enter();
            let snap = engine.start(req).map_err(|e| e.to_string())?;
            serde_json::to_string(&snap).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Requests cooperative stop and guaranteed heat-off cleanup for the active run.
    pub async fn stop_run(this: Instance<Self>) -> Result<String, String> {
        let engine = this.with(|s| Arc::clone(&s.engine));
        blocking(move || {
            let snap = engine.stop().map_err(|e| e.to_string())?;
            serde_json::to_string(&snap).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?
    }

    /// Cancels any active run and waits for heat-off cleanup before desktop window or app exit.
    pub async fn shutdown(this: Instance<Self>) -> Result<(), String> {
        let (engine, rt) = this.with(|s| (Arc::clone(&s.engine), Arc::clone(&s.rt)));
        blocking(move || {
            rt.block_on(engine.shutdown(Duration::from_secs(12)));
        })
        .await
        .map_err(|e| format!("worker join error: {e}"))?;
        Ok(())
    }

    /// Subscribes `listener` to every live run snapshot update on the engine thread; call the returned stop handle to unsubscribe.
    pub async fn on_snapshot(
        this: Instance<Self>,
        #[args(snapshotJson)] listener: Callback<String>,
    ) -> Stop {
        let (mut rx, rt) = this.with(|s| (s.engine.subscribe(), Arc::clone(&s.rt)));
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_task = Arc::clone(&cancelled);

        spawn(async move {
            if let Ok(initial) = serde_json::to_string(&rx.borrow_and_update().clone()) {
                listener.post(initial);
            }
            while !cancelled_task.load(Ordering::Relaxed) {
                let rt_wait = Arc::clone(&rt);
                let Ok((next_rx, outcome)) = blocking(move || {
                    let res = rt_wait.block_on(async {
                        tokio::time::timeout(Duration::from_millis(350), rx.changed()).await
                    });
                    match res {
                        Ok(Ok(())) => {
                            let payload =
                                serde_json::to_string(&rx.borrow_and_update().clone()).ok();
                            (rx, WatchOutcome::Changed(payload))
                        }
                        Ok(Err(_)) => (rx, WatchOutcome::Closed),
                        Err(_) => (rx, WatchOutcome::Timeout),
                    }
                })
                .await
                else {
                    break;
                };
                rx = next_rx;
                match outcome {
                    WatchOutcome::Closed => break,
                    WatchOutcome::Timeout => {}
                    WatchOutcome::Changed(Some(json)) => {
                        if !cancelled_task.load(Ordering::Relaxed) {
                            listener.post(json);
                        }
                    }
                    WatchOutcome::Changed(None) => {}
                }
            }
        });

        Stop::new(move || {
            cancelled.store(true, Ordering::Relaxed);
        })
    }
}

enum WatchOutcome {
    Changed(Option<String>),
    Timeout,
    Closed,
}
