[English](README.md) | [简体中文](README_zh.md)

# SlimeNRF Bed Calibrator

Experimental companion workbench for
[SlimeVR-Tracker-nRF](https://github.com/jitingcn/SlimeVR-Tracker-nRF). It drives
a Bambu Lab printer heat bed as a controlled thermal source while reading live
tracker temperatures from a
[SlimeVR-Tracker-nRF-Receiver](https://github.com/jitingcn/SlimeVR-Tracker-nRF-Receiver).

Built with a shared Rust core (`bedcal-core`), a Native Shell (`nsh` 0.11.0)
desktop and web interface, and a loopback HTTP/WebSocket + CLI server
(`slime-bed-cal`). Supports Native Desktop on Windows and Linux, Loopback Web UI
in any local browser, and CLI operation.

## Experimental Status

This project is experimental. Calibration accuracy, repeatability, and practical
benefit have not been proven across all hardware combinations. Do not rely on it
as a production calibration system.

Printer, tracker, and receiver firmware updates can alter the interfaces this
tool uses. Verify behavior on your exact models and firmware revisions.

## Safety

This tool commands a real printer heat bed. Keep the printer attended throughout
every run, keep the printer's built-in thermal protections enabled, and confirm
directly on the printer screen that the bed target returns to 0 °C after every
run. Crashes, power loss, USB disconnects, or network drops can prevent software
cleanup from reaching the printer.

Test your workflow with GUI **Simulation** (40x local physics model, zero real
heat commands) or CLI `--dry-run` before heating real hardware. This project is
not affiliated with or endorsed by Bambu Lab or SlimeVR.

## Thermal Control & Hold Timing

- **Ambient-invariant heating rate:** A closed-loop cascade controller combines
  feedforward, sliding-window OLS rate estimation (`dT/dt` over a 75 s window),
  and an adaptive ambient-loss observer (`d_hat` in `[-8, +25] °C`) with
  anti-windup across heating lag, passive cooling lag, and bed safety caps. It
  tracks the configured tracker heating rate (default `0.5 °C/min`, well below
  SlimeNRF's `2.4 °C/min` firmware discard gate) across cold, nominal, and warm
  rooms as well as mid-run drafts.
- **Firmware-aligned temperature ceiling:** Default end temperature is `44.5 °C`
  because SlimeNRF T-Cal defaults cover `[10, 45) °C` in `0.5 °C` bins and
  discard samples `>= 45.0 °C`.
- **Accurate hold timing:** A dedicated hold state machine separates mean
  tracking from per-tracker bounds to tolerate real spatial gradients across a
  heat bed, applies `0.5 °C` Schmitt hysteresis against HID quantization jitter,
  pauses dwell counting during brief RF dropouts without discarding prior
  verified soak seconds, and resets cleanly if cumulative dropouts exceed the
  grace cap.
- **Magnetic bed safety guard:** Detects negative indoor temperatures caused by
  SlimeNRF magnetometer disturbance inversion on magnetic beds and stops heating
  immediately, advising `send all mag off`.
- **Guaranteed heat-off cleanup:** Stop, Ctrl-C, window close, errors, and
  normal completion issue `M104 S0` and `M140 S0` (with bounded reconnect and
  status verification) and report explicitly whether zero target was confirmed.
  `--keep-heat` applies only to clean completion, never to stop or safety aborts.

## Platforms & Interfaces

| Surface | Entry | Notes |
| --- | --- | --- |
| **Windows Native Desktop** | Packaged NSH desktop app (`nsh package --target windows`) | Native Win32 UI + in-process Rust HID/CDC/MQTT via `bedcal-native`. |
| **Linux Native Desktop** | Packaged NSH desktop app (`nsh package --target linux`) | Native GTK 4 UI + in-process Rust HID/CDC/MQTT via `bedcal-native`. |
| **Loopback Web UI** | `slime-bed-cal web` | Serves the packaged NSH Web bundle strictly on `127.0.0.1` with DNS-rebinding Host checks, random session token auth on all reads/writes, strict CSP, and authenticated WebSocket streaming. |
| **CLI** | `slime-bed-cal <command>` | `discover`, `printer-status`, `read-temp`, `calibrate`, `set-bed`, `ramp`, `send-tcal-off`, `web`. |

## Requirements

- Bambu Lab printer with LAN Only mode enabled on a trusted private LAN.
- Trackers running compatible SlimeVR-Tracker-nRF firmware.
- Compatible SlimeVR-Tracker-nRF-Receiver exposing USB HID VID:PID `1209:7690`
  (and USB CDC serial when using automatic `send all tcal auto off`).
- From source: Rust (edition 2024, `cargo`), `nsh` `0.11.0`, and GTK 4 dev
  libraries on Linux.

### Linux USB HID Permissions

Install a udev rule so your desktop user can open the receiver without root:

```bash
echo 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="7690", TAG+="uaccess"' \
  | sudo tee /etc/udev/rules.d/99-slimevr-receiver.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and replug the receiver after installing the rule.

## Quick Start

### Run Native Desktop App from Source

```bash
nsh run
```

### Run Loopback Web UI

Build the Web UI bundle once, then start `slime-bed-cal web`:

```bash
nsh package --target web -o web-dist
cargo run -p bedcal-server -- web
```

For a single self-contained binary with embedded Web UI assets:

```bash
nsh package --target web -o web-dist
cargo build --release -p bedcal-server --features embed-web
./target/release/slime-bed-cal web
```

Options:

```bash
slime-bed-cal web --port 8765 --no-browser
slime-bed-cal web --config path/to/slime-bed-cal.toml
```

### GUI Workflow

1. Open **Manage / Scan…** in the left device rail (or **Devices** drawer on
   narrow windows) to discover Bambu printers on your private LAN or add one
   manually. Enter its LAN access code.
2. Check live HID receiver detection and select (or leave on auto-detect) the
   SlimeNRF USB CDC serial port used for final `send all tcal auto off`.
3. Run **Test Printer** and **Check Trackers** to verify both links, or toggle
   **Simulation** to preview the physics model and curves without real heat.
4. Pick **Smooth Ramp** (recommended, default `0.5 °C/min` to `44.5 °C`) or
   **Step & Hold** in the **Profile** tab, adjust hold duration and bed safety
   cap, and click **Start Calibration**.
5. **Stop & Turn Off Bed** stays accessible throughout every run. Switch
   languages (`中文` / `EN`) or light/dark theme at any time without interrupting
   an active run.

## Configuration (`slime-bed-cal.toml`)

Native Desktop, Loopback Web UI, and CLI share the same `slime-bed-cal.toml`
format (preserving compatibility with existing `[printer]` and `[[printers]]`
files). Resolution order: `--config`, `SLIME_BED_CAL_CONFIG`,
`./slime-bed-cal.toml`, then your OS config directory
(`~/.config/slimenrf-bed-calibrator/slime-bed-cal.toml` on Linux,
`%APPDATA%\slimenrf-bed-calibrator\slime-bed-cal.toml` on Windows).

```bash
cp slime-bed-cal.example.toml slime-bed-cal.toml
```

`slime-bed-cal.toml`, `slime-bed-cal*.local.toml`, and `.env*` are gitignored.
Never commit credentials.

```toml
[[printers]]
id = "lab-a1"
name = "Bambu A1"
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
# serial is optional and auto-detected from the printer's LAN TLS certificate.
# tls_fingerprint = "OPTIONAL_SHA256_HEX"
```

## CLI Examples

```bash
# Discover Bambu printers on private LAN
slime-bed-cal discover

# Verify printer MQTT connection and bed temperature
slime-bed-cal printer-status --printer-id lab-a1

# Read live tracker temperatures for 10 seconds
slime-bed-cal read-temp --seconds 10

# Dry-run physics simulation from CLI
slime-bed-cal calibrate --dry-run --end 34 --final-hold 60

# Run smooth-ramp calibration and log CSV
slime-bed-cal calibrate --printer-id lab-a1 --mode smooth --rate 0.5 --end 44.5 --final-hold 180 --csv temp_cal.csv

# Run step-and-hold calibration
slime-bed-cal calibrate --printer-id lab-a1 --mode step --step 2.0 --step-hold 120 --end 44.5 --final-hold 180

# Manually send receiver T-Cal auto-off command (1200 baud is always rejected to protect USB DFU)
slime-bed-cal send-tcal-off
```

## CSV Output

Calibration refuses to overwrite an existing file (`create_new`). Columns:

| Column | Meaning |
| --- | --- |
| `elapsed_s` | Monotonic seconds since start |
| `phase` | Calibration phase (`ramping`, `holding`, `paused_stale`, `final_hold`, etc.) |
| `target_c` | Active stage target temperature (°C) |
| `bed_actual_c` | Measured heat-bed temperature from MQTT report (°C) |
| `bed_target_c` | Commanded integer heat-bed setpoint (°C) |
| `rate_c_per_min` | Sliding-window OLS tracker heating rate (°C/min) |
| `hold_elapsed_s` | Verified hold soak elapsed seconds |
| `tracker_id` | SlimeNRF receiver tracker ID |
| `temp_c` | Decoded tracker temperature (°C) |
| `packet_type` | SlimeNRF HID packet type (`0` or `2`) |
| `raw_temp` | Raw encoded temperature byte |
| `rssi` | Raw receiver RSSI byte |

## Security & Privacy

- Loopback Web UI binds strictly to `127.0.0.1`, enforces exact
  `Host: 127.0.0.1:<port>` on every HTTP and WebSocket route to block DNS
  rebinding, requires a per-process 256-bit `X-Slime-Cal-Token` (constant-time
  compared) on all `/api/*` reads and mutations, enforces `Origin` and
  `Sec-Fetch-Site` on mutations and WebSocket upgrades, and ships a strict CSP
  (`style-src 'self'`, `object-src 'none'`, `frame-ancestors 'none'`).
- Stored `access_code` values and raw printer/receiver serials are never echoed
  over HTTP or native bridge payloads. Config files are written atomically with
  `0600` permissions on Unix.
- Bambu LAN connections unconditionally reject non-LAN IPs (including
  IPv4-mapped IPv6 addresses), enforce BBL X.509 issuer + matching serial CN +
  real TLS signature verification in self-signed mode, and honor optional
  SHA-256 certificate fingerprint pins in both self-signed and system-CA modes.
- Receiver serial refuses `1200` baud to prevent accidental nRF52 USB DFU entry.

Report security issues according to [SECURITY.md](SECURITY.md).

## Development & Packaging

```bash
# Rust tests & lints
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --manifest-path ext/bedcal-native/Cargo.toml --all-targets -- -D warnings

# NSH type check, bundle check, and headless UI tests (using an isolated config)
nsh check
nsh build
SLIME_BED_CAL_CONFIG=/tmp/bedcal-test.toml nsh test App.test.tsx

# Package targets
nsh package --target web -o web-dist
nsh package --target linux
nsh package --target windows
cargo build --release -p bedcal-server --features embed-web
```

## License

Licensed under the [MIT License](LICENSE).
