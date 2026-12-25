[English](README.md) | [简体中文](README_zh.md)

# SlimeNRF Bed Calibrator

Precision thermal calibration workbench for [SlimeVR-Tracker-nRF](https://github.com/jitingcn/SlimeVR-Tracker-nRF). It controls a Bambu Lab 3D printer heat bed over your private LAN as a closed-loop thermal chamber while streaming live tracker temperatures from a [SlimeVR-Tracker-nRF-Receiver](https://github.com/jitingcn/SlimeVR-Tracker-nRF-Receiver) over USB HID.

Built with a shared Rust engine (`bedcal-core`), a Native Shell (`nsh` 0.11.0) GUI for Windows and Linux, a self-contained loopback Web UI server, and a scriptable CLI (`slime-bed-cal`).

![SlimeNRF Bed Calibrator Light Workbench](docs/screenshots/workbench-light-en.png)

> [!WARNING]
> **Experimental software.** Calibration accuracy, repeatability, and practical drift improvement have not been proven across all hardware combinations. Do not treat this tool as a production calibration system.

> [!CAUTION]
> **Real heat-bed safety.** Keep the printer attended throughout every run, keep printer firmware thermal protections enabled, and verify directly on the printer screen that the bed target returns to `0 °C` after every run. Always preview your workflow in **Simulation** mode (40x local physics model, zero real heat) before heating hardware. This project is not affiliated with or endorsed by Bambu Lab or SlimeVR.

---

## Why Use SlimeNRF Bed Calibrator

SlimeNRF gyro temperature calibration (`T-Cal`) expects slow, steady tracker warming across `[10, 45) °C` and discards samples when heating exceeds `2.4 °C/min` or reaches `45.0 °C`. Controlling a bare heat bed manually or with fixed bed offsets causes heating rates to drift wildly between winter rooms, warm enclosures, and thick silicone pads.

| Challenge | How `bedcal-core` Solves It |
| --- | --- |
| **Ambient temperature drift** | Closed-loop cascade controller combines feedforward, a 75 s sliding-window OLS rate estimator (`dT/dt`), and an adaptive ambient-loss observer (`d_hat` in `[-8, +25] °C`) with anti-windup. Holds `0.5 °C/min` across cold rooms, warm enclosures, and mid-run drafts. |
| **Inaccurate hold timers** | Dedicated hold state machine separates mean tracking from per-tracker bounds, applies `0.5 °C` Schmitt hysteresis against `0.5 °C` HID quantization jitter, and pauses dwell counting during short RF dropouts without resetting verified soak seconds. |
| **Firmware ceiling mismatch** | Defaults to `44.5 °C` final target so trackers finish inside SlimeNRF's `[10, 45) °C` bin range without overshooting the `45.0 °C` discard limit. |
| **Magnetic bed sensor inversion** | Detects negative indoor tracker temperatures caused by magnetic-bed magnetometer disturbance and aborts heating immediately, advising `send all mag off`. |
| **Safe heat-off cleanup** | Stop, Ctrl-C, window close, errors, and normal completion issue `M104 S0` and `M140 S0` with status verification and display an explicit bed-off confirmation banner. |

---

## Quick Start (3 Steps)

### 1. Download a Release (No Toolchain Required)

Grab the latest archive from [GitHub Releases](https://github.com/jitingcn/slimenrf-bed-calibrator/releases):

- **Windows x86_64** (`slimenrf-bed-calibrator-*-windows-x86_64.zip`)
  - Native desktop app: `SlimeNRF Bed Calibrator\SlimeNRF Bed Calibrator.exe`
  - Standalone Web UI & CLI: `slime-bed-cal.exe web`
- **Linux x86_64** (`slimenrf-bed-calibrator-*-linux-x86_64.tar.gz`)
  - Native desktop app: `SlimeNRF Bed Calibrator/SlimeNRF Bed Calibrator` (requires GTK 4.14+, e.g. Ubuntu 24.04+)
  - Standalone Web UI & CLI: `./slime-bed-cal web`

On Linux, install the udev rule once so the desktop user can access the SlimeNRF USB HID receiver without root:

```bash
echo 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="7690", TAG+="uaccess"' \
  | sudo tee /etc/udev/rules.d/99-slimevr-receiver.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Unplug and replug the receiver after adding the rule.

### 2. Try Simulation First (Zero Real Heat)

1. Launch **SlimeNRF Bed Calibrator** (or run `slime-bed-cal web` and open the printed `http://127.0.0.1:<port>` URL).
2. Toggle **Simulation** on in the top status card and set a simulated room temperature (e.g. `15 °C`).
3. Click **Start Calibration** to watch the 40x local thermal plant drive the live curves, ambient compensation readout, tracker cards, and hold countdown. Click **Stop & Turn Off Bed** at any time to verify the safety confirmation banner.

### 3. Run on Real Hardware

1. Enable **LAN Only Mode** on your Bambu Lab printer on a private LAN and note its 8-character **Access Code**.
2. Click **Manage / Scan...** in the left device rail (or **Devices** on narrow windows) to scan your LAN in one click, pick your printer, enter its access code, and save.
3. Plug in your SlimeNRF USB HID receiver (`1209:7690`). Use **Test Printer** and **Check Trackers** to verify both connections.
4. Choose **Smooth Ramp** (recommended, `0.5 °C/min` to `44.5 °C`, `180 s` final hold) or **Step & Hold** in the **Profile** tab, turn off **Simulation**, and click **Start Calibration**.

---

## Interface Tour

### Live Thermal Workbench (Light & Dark Themes)

Switch between **Light**, **Dark**, and **System** appearances or between **English** and **简体中文** at any time without interrupting an active calibration run.

![SlimeNRF Bed Calibrator Dark Workbench](docs/screenshots/workbench-dark-en.png)

### Per-Tracker Live Readings & Pre-Run Filtering

Inspect every active tracker's live temperature, delta to stage target, RF signal strength (`RSSI`), and freshness status. Toggle individual trackers before starting to exclude any sensor you do not want gating the hold band.

![Live Per-Tracker Readings](docs/screenshots/trackers-en.png)

### Dual Control Profiles & Tuning

Switch between **Smooth Ramp** (continuous rate-controlled ascent with final soak) and **Step & Hold** (discrete multi-plateau dwells). Core parameters stay upfront while advanced tolerances, bed tracking limits, and receiver `T-Cal` auto-off controls tuck into a collapsible section.

![Calibration Profile Settings](docs/screenshots/profile-en.png)

---

## Platforms & Security

| Target | Entry Point | Highlights |
| --- | --- | --- |
| **Windows Native Desktop** | `SlimeNRF Bed Calibrator.exe` | Native Win32 shell + in-process Rust HID/CDC/MQTT via `bedcal-native`. |
| **Linux Native Desktop** | `SlimeNRF Bed Calibrator` | Native GTK 4 shell + in-process Rust HID/CDC/MQTT via `bedcal-native`. |
| **Loopback Web UI** | `slime-bed-cal web` | Single binary with embedded NSH Web bundle, strictly bound to `127.0.0.1`. |
| **CLI** | `slime-bed-cal <cmd>` | Scriptable `discover`, `printer-status`, `read-temp`, `calibrate`, `set-bed`, `ramp`, `send-tcal-off`, `web`. |

### Security & Privacy Defaults

- **Loopback isolation:** Web UI binds strictly to `127.0.0.1`, enforces exact `Host: 127.0.0.1:<port>` on HTTP and WebSocket routes against DNS rebinding, requires a per-process 256-bit `X-Slime-Cal-Token` on all `/api/*` reads and writes, verifies `Origin` and `Sec-Fetch-Site`, and ships a strict CSP.
- **Credential protection:** Stored printer access codes and raw serial numbers are never echoed back to the UI. Config files are written atomically with `0600` permissions on Unix. `slime-bed-cal.toml` is gitignored.
- **Strict Bambu LAN TLS:** Rejects non-LAN IPs (including IPv4-mapped IPv6), verifies Bambu X.509 issuer + serial CN + TLS signature in self-signed mode, and supports optional SHA-256 certificate fingerprint pinning.
- **USB DFU guard:** Receiver serial always rejects `1200` baud to prevent accidental nRF52 bootloader entry.

Report security issues per [SECURITY.md](SECURITY.md).

---

## Configuration & CLI

Desktop, Web UI, and CLI share one `slime-bed-cal.toml` file (resolved in order `--config`, `SLIME_BED_CAL_CONFIG`, `./slime-bed-cal.toml`, then `~/.config/slimenrf-bed-calibrator/slime-bed-cal.toml` on Linux or `%APPDATA%\slimenrf-bed-calibrator\slime-bed-cal.toml` on Windows).

```toml
[[printers]]
id = "lab-a1"
name = "Bambu A1"
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
# serial is auto-detected from the printer's LAN TLS certificate when omitted.
# tls_fingerprint = "OPTIONAL_SHA256_HEX"
```

```bash
# Discover Bambu printers on private LAN
slime-bed-cal discover

# Launch local Web UI on a custom port
slime-bed-cal web --port 8765

# Run 40x CLI physics simulation (zero hardware)
slime-bed-cal calibrate --dry-run --sim-ambient 15 --end 44.5 --final-hold 180

# Run smooth-ramp calibration and log CSV
slime-bed-cal calibrate --printer-id lab-a1 --mode smooth --rate 0.5 --end 44.5 --final-hold 180 --csv temp_cal.csv

# Run step-and-hold calibration
slime-bed-cal calibrate --printer-id lab-a1 --mode step --step 2.0 --step-hold 120 --end 44.5 --final-hold 180

# Manually send receiver T-Cal auto-off command
slime-bed-cal send-tcal-off
```

<details>
<summary><strong>CSV Output Columns</strong> (refuses to overwrite existing files)</summary>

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

</details>

<details>
<summary><strong>Build & Package from Source</strong> (Rust 2024 + NSH 0.11.0)</summary>

Prerequisites: Rust stable (`edition 2024`), `nsh` `0.11.0`, and GTK 4 dev libraries on Linux (`libgtk-4-dev libudev-dev pkg-config`).

```bash
# Run native desktop app directly
nsh run

# Rust checks & tests
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --manifest-path ext/bedcal-native/Cargo.toml --all-targets -- -D warnings

# NSH type check, bundle check, and headless UI tests (isolated config)
nsh check
nsh build
SLIME_BED_CAL_CONFIG=/tmp/bedcal-test.toml nsh test App.test.tsx

# Package Web bundle + single-binary embedded Web/CLI server
nsh package --target web -o web-dist
cargo build --release -p bedcal-server --features embed-web

# Package native desktop apps
nsh package --target linux
nsh package --target windows
```

</details>

## License

Licensed under the [MIT License](LICENSE).
