//! CLI entry point and loopback Web UI server launcher for SlimeNRF Bed Calibrator.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::{Args, Parser, Subcommand, ValueEnum};
use tokio_util::sync::CancellationToken;

use bedcal_core::bambu::discovery::discover_printers_lan;
use bedcal_core::config::{
    DEFAULT_MQTT_PORT, PrinterOverrides, load_app_config, merge_printer_config,
    resolve_default_config_path,
};
use bedcal_core::masking::{mask_host, mask_serial};
use bedcal_core::serial::{DEFAULT_RECEIVER_BAUD, TCAL_AUTO_OFF_COMMAND};
use bedcal_core::session::CalibratorEngine;
use bedcal_core::types::{
    CalibrationMode, CalibrationProfile, DEFAULT_DISCOVER_SECONDS, DEFAULT_END_TEMP_C,
    DEFAULT_FINAL_HOLD_SECONDS, DEFAULT_FINAL_TRACKER_MIN_C, DEFAULT_HOLD_TOLERANCE_C,
    DEFAULT_MAX_BED_CAP_C, DEFAULT_STALE_RESET_SECONDS, DEFAULT_STALE_SECONDS,
    DEFAULT_START_TEMP_C, DEFAULT_STEP_HOLD_SECONDS, DEFAULT_STEP_TEMP_C,
    DEFAULT_TARGET_RATE_C_PER_MIN, RunAction, RunStatus, StartRunRequest,
};
use bedcal_server::web_server::{WebServerConfig, bind_loopback_server};

#[derive(Debug, Parser)]
#[command(
    name = "slime-bed-cal",
    about = "SlimeNRF heat-bed temperature calibration workbench (Web UI + CLI)"
)]
struct Cli {
    /// Path to slime-bed-cal.toml configuration file.
    #[arg(long, global = true, env = "SLIME_BED_CAL_CONFIG")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Launch the local-only Web UI on 127.0.0.1.
    Web(WebArgs),
    /// Discover Bambu Lab printers on local private networks.
    Discover(DiscoverArgs),
    /// Check Bambu Lab printer MQTT connectivity and current bed temperature.
    PrinterStatus(PrinterArgs),
    /// Read tracker temperatures from a connected SlimeNRF USB HID receiver.
    ReadTemp(ReadTempArgs),
    /// Set the Bambu heat bed to a fixed target temperature (nozzle forced to 0 C).
    SetBed(SetBedArgs),
    /// Send the T-Cal auto-off command to the SlimeNRF receiver USB CDC console.
    SendTcalOff(TcalOffArgs),
    /// Run closed-loop ambient-invariant tracker temperature calibration.
    Calibrate(CalibrateArgs),
    /// Run open-loop step ramp on the heat bed without tracker feedback.
    Ramp(CalibrateArgs),
}

#[derive(Debug, Args)]
struct WebArgs {
    /// Loopback TCP port (0 selects an available ephemeral port).
    #[arg(long, default_value_t = 8765)]
    port: u16,
    /// Do not print a browser open prompt or auto-launch the system browser.
    #[arg(long)]
    no_browser: bool,
    /// Override directory containing packaged NSH web assets.
    #[arg(long)]
    web_dir: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct DiscoverArgs {
    #[arg(long, default_value_t = DEFAULT_MQTT_PORT)]
    port: u16,
}

#[derive(Debug, Args, Default)]
struct PrinterArgs {
    #[arg(long)]
    printer_id: Option<String>,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Args)]
struct ReadTempArgs {
    #[arg(long, default_value_t = 10.0)]
    seconds: f64,
    #[arg(long, default_value = "all")]
    tracker_ids: String,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Args)]
struct SetBedArgs {
    temp_c: i32,
    #[arg(long)]
    printer_id: Option<String>,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Args)]
struct TcalOffArgs {
    #[arg(long, default_value = "")]
    serial_port: String,
    #[arg(long, default_value_t = DEFAULT_RECEIVER_BAUD)]
    baud: u32,
    #[arg(long, default_value = TCAL_AUTO_OFF_COMMAND)]
    command: String,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliMode {
    Smooth,
    Step,
}

#[derive(Debug, Args)]
struct CalibrateArgs {
    #[arg(long)]
    printer_id: Option<String>,
    #[arg(long, value_enum, default_value_t = CliMode::Smooth)]
    mode: CliMode,
    #[arg(long, default_value_t = DEFAULT_START_TEMP_C)]
    start: f64,
    #[arg(long, default_value_t = DEFAULT_END_TEMP_C)]
    end: f64,
    #[arg(long, default_value_t = DEFAULT_TARGET_RATE_C_PER_MIN)]
    rate: f64,
    #[arg(long, default_value_t = DEFAULT_MAX_BED_CAP_C)]
    max_bed: i32,
    #[arg(long, default_value_t = DEFAULT_STEP_TEMP_C)]
    step: f64,
    #[arg(long, default_value_t = DEFAULT_STEP_HOLD_SECONDS)]
    step_hold: u32,
    #[arg(long, default_value_t = DEFAULT_FINAL_HOLD_SECONDS)]
    final_hold: u32,
    #[arg(long, default_value_t = DEFAULT_HOLD_TOLERANCE_C)]
    hold_tol: f64,
    #[arg(long, default_value_t = DEFAULT_FINAL_TRACKER_MIN_C)]
    final_tracker_min: f64,
    #[arg(long, default_value = "all")]
    tracker_ids: String,
    #[arg(long, default_value_t = DEFAULT_DISCOVER_SECONDS)]
    discover_seconds: f64,
    #[arg(long, default_value_t = DEFAULT_STALE_SECONDS)]
    stale_seconds: f64,
    #[arg(long, default_value_t = DEFAULT_STALE_RESET_SECONDS)]
    stale_reset_seconds: f64,
    #[arg(long)]
    csv: Option<String>,
    #[arg(long, default_value = "")]
    serial_port: String,
    #[arg(long, default_value_t = DEFAULT_RECEIVER_BAUD)]
    serial_baud: u32,
    #[arg(long)]
    no_tcal_off: bool,
    #[arg(long)]
    keep_heat: bool,
    #[arg(long)]
    dry_run: bool,
    #[arg(long, default_value_t = 22.0)]
    sim_ambient: f64,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let config_path = resolve_default_config_path(cli.config);
    let engine = CalibratorEngine::new(config_path.clone());

    match cli.command {
        Command::Web(args) => run_web(engine, args).await,
        Command::Discover(args) => run_discover(args).await,
        Command::PrinterStatus(args) => {
            if let Ok(cfg) = load_app_config(&config_path, false)
                && let Ok(merged) = merge_printer_config(
                    &PrinterOverrides {
                        printer_selector: args.printer_id.clone(),
                        ..Default::default()
                    },
                    &cfg,
                )
            {
                if let Some(host) = merged.host.as_deref() {
                    println!("Printer host: {}", mask_host(host));
                }
                if let Some(serial) = merged.serial.as_deref() {
                    println!("Printer serial: {}", mask_serial(serial));
                }
            }
            run_engine_action(
                engine,
                StartRunRequest {
                    action: RunAction::PrinterStatus,
                    printer_selector: args.printer_id,
                    dry_run: args.dry_run,
                    read_seconds: 5.0,
                    set_bed_temp_c: None,
                    profile: CalibrationProfile::default(),
                },
            )
            .await
        }
        Command::ReadTemp(args) => {
            let profile = CalibrationProfile {
                tracker_ids: args.tracker_ids,
                ..Default::default()
            };
            run_engine_action(
                engine,
                StartRunRequest {
                    action: RunAction::ReadTemp,
                    printer_selector: None,
                    dry_run: args.dry_run,
                    read_seconds: args.seconds,
                    set_bed_temp_c: None,
                    profile,
                },
            )
            .await
        }
        Command::SetBed(args) => {
            run_engine_action(
                engine,
                StartRunRequest {
                    action: RunAction::SetBed,
                    printer_selector: args.printer_id,
                    dry_run: args.dry_run,
                    read_seconds: 5.0,
                    set_bed_temp_c: Some(args.temp_c),
                    profile: CalibrationProfile::default(),
                },
            )
            .await
        }
        Command::SendTcalOff(args) => {
            let profile = CalibrationProfile {
                receiver_serial_port: args.serial_port,
                receiver_serial_baud: args.baud,
                tcal_off_command: args.command,
                ..Default::default()
            };
            run_engine_action(
                engine,
                StartRunRequest {
                    action: RunAction::SendTcalOff,
                    printer_selector: None,
                    dry_run: args.dry_run,
                    read_seconds: 5.0,
                    set_bed_temp_c: None,
                    profile,
                },
            )
            .await
        }
        Command::Calibrate(args) => {
            run_engine_action(engine, build_calibrate_request(RunAction::Calibrate, args)).await
        }
        Command::Ramp(args) => {
            run_engine_action(engine, build_calibrate_request(RunAction::Ramp, args)).await
        }
    }
}

fn build_calibrate_request(action: RunAction, args: CalibrateArgs) -> StartRunRequest {
    let profile = CalibrationProfile {
        mode: match args.mode {
            CliMode::Smooth => CalibrationMode::SmoothRamp,
            CliMode::Step => CalibrationMode::StepHold,
        },
        start_temp_c: args.start,
        end_temp_c: args.end,
        target_rate_c_per_min: args.rate,
        max_bed_temp_c: args.max_bed,
        step_temp_c: args.step,
        step_hold_seconds: args.step_hold,
        final_hold_seconds: args.final_hold,
        hold_tolerance_c: args.hold_tol,
        final_tracker_min_c: args.final_tracker_min,
        tracker_ids: args.tracker_ids,
        discover_seconds: args.discover_seconds,
        stale_seconds: args.stale_seconds,
        stale_reset_seconds: args.stale_reset_seconds,
        csv_path: args.csv,
        receiver_serial_port: args.serial_port,
        receiver_serial_baud: args.serial_baud,
        final_tcal_auto_off: !args.no_tcal_off,
        turn_off_heat_on_finish: !args.keep_heat,
        sim_ambient_c: args.sim_ambient,
        ..Default::default()
    };

    StartRunRequest {
        action,
        printer_selector: args.printer_id,
        dry_run: args.dry_run,
        read_seconds: 10.0,
        set_bed_temp_c: None,
        profile,
    }
}

async fn run_web(engine: Arc<CalibratorEngine>, args: WebArgs) -> ExitCode {
    let server = match bind_loopback_server(
        engine,
        WebServerConfig {
            port: args.port,
            web_dir: args.web_dir,
        },
    )
    .await
    {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Failed to start web UI: {err}");
            return ExitCode::FAILURE;
        }
    };

    let url = server.url();
    println!("SlimeNRF Bed Calibrator Web UI listening on {url}");
    if !args.no_browser {
        println!("Open {url} in your local browser. Press Ctrl+C to stop safely.");
    }

    let shutdown = CancellationToken::new();
    spawn_signal_watcher(shutdown.clone());

    match server.serve_until(shutdown).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Web server exited with error: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run_discover(args: DiscoverArgs) -> ExitCode {
    println!("Scanning local private network for Bambu Lab printers...");
    let found = discover_printers_lan(args.port).await;
    if found.is_empty() {
        println!("No Bambu Lab printers discovered.");
        return ExitCode::SUCCESS;
    }
    for printer in found {
        println!(
            "host={} serial={} source={} port={}",
            printer.host, printer.masked_serial, printer.source, printer.port
        );
    }
    ExitCode::SUCCESS
}

async fn run_engine_action(engine: Arc<CalibratorEngine>, req: StartRunRequest) -> ExitCode {
    if let Err(err) = engine.start(req) {
        eprintln!("Failed to start task: {err}");
        return ExitCode::FAILURE;
    }

    let signal_stop = CancellationToken::new();
    spawn_signal_watcher(signal_stop.clone());

    let mut rx = engine.subscribe();
    let mut last_log_seq = 0u64;

    loop {
        tokio::select! {
            _ = signal_stop.cancelled() => {
                eprintln!("\nInterrupt received; stopping task and turning off heat bed...");
                let _ = engine.stop();
                engine.shutdown(Duration::from_secs(12)).await;
                return ExitCode::from(130);
            }
            changed = rx.changed() => {
                if changed.is_err() {
                    break;
                }
                let snap = rx.borrow_and_update().clone();
                for entry in &snap.logs {
                    if entry.seq > last_log_seq {
                        println!("[{}] {}", entry.time, entry.text);
                        last_log_seq = entry.seq;
                    }
                }
                match snap.status {
                    RunStatus::Succeeded => return ExitCode::SUCCESS,
                    RunStatus::Cancelled => return ExitCode::from(130),
                    RunStatus::Failed => {
                        if let Some(detail) = snap.message_detail {
                            eprintln!("Task failed: {detail}");
                        }
                        return ExitCode::FAILURE;
                    }
                    RunStatus::Idle | RunStatus::Running | RunStatus::Stopping => {}
                }
            }
        }
    }
    ExitCode::SUCCESS
}

fn spawn_signal_watcher(cancel: CancellationToken) {
    tokio::spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let mut sigterm = signal(SignalKind::terminate()).ok();
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = async {
                    if let Some(ref mut s) = sigterm {
                        s.recv().await;
                    } else {
                        std::future::pending::<()>().await;
                    }
                } => {}
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        cancel.cancel();
    });
}
