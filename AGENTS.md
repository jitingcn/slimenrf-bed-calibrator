# PROJECT KNOWLEDGE BASE

**Repository:** `/home/jiting/Projects/smolslime/slimenrf-bed-calibrator`
**Branch:** `main`

## OVERVIEW

Experimental Rust + Native Shell (`nsh 0.11.0`) thermal calibration workbench for `jitingcn/SlimeVR-Tracker-nRF`. Drives a Bambu Lab heat bed over LAN MQTT while reading SlimeNRF tracker temperatures over USB HID and sending receiver console commands over USB CDC. Ships one shared Rust core across three surfaces: Native Desktop (Windows & Linux via `ext/bedcal-native`), Loopback Web UI (`slime-bed-cal web` serving packaged NSH Web assets), and CLI (`slime-bed-cal`).

## STRUCTURE

```text
slimenrf-bed-calibrator/
|-- crates/
|   |-- bedcal-core/             # Thermal controller, hold state machine, physics sim, HID/CDC/MQTT/TLS, config, session engine
|   `-- bedcal-server/           # Loopback Axum HTTP+WS host (optional embed-web) & clap CLI (`slime-bed-cal`)
|-- ext/bedcal-native/           # Target-gated NSH native module (`#[native_module("bedcal-native")]`) for desktop
|-- src/
|   |-- ui/                      # App-owned styled wrappers over `nsh/base` + token styles + UiGallery
|   |-- transport/               # Unified async transport (`native.ts` via `bedcal-native`, `web.ts` via HTTP+WS)
|   |-- store/                   # Reactive signals (`appStore.ts`) and bilingual `zh-Hans`/`en` copy (`i18n.ts`)
|   |-- components/              # TitleBar, DeviceRail, PrinterDialog, ThermalChart, TrackerGrid, ProfileConfig, LogConsole
|   `-- pages/                   # WorkbenchPage
|-- App.tsx / App.test.tsx       # NSH entry point (hidden title bar, close-guard cleanup) and headless UI test suite
|-- nsh.json / theme.json        # NSH 0.11.0 manifest (target-gated desktop Rust) and light/dark semantic tokens
|-- DESIGN.md                    # Design system, layout spec, and Motion Inventory
|-- README.md / README_zh.md     # Bilingual user docs
`-- .github/workflows/ci.yml     # Rust quality, NSH tests, Linux/Windows desktop + CLI/Web packages
```

## WHERE TO LOOK

| Task | Location | Notes |
| --- | --- | --- |
| Cascade thermal controller | `crates/bedcal-core/src/thermal/controller.rs` | Ambient disturbance observer `d_hat`, anti-windup, braking zone, stale freeze |
| Hold timing state machine | `crates/bedcal-core/src/thermal/hold.rs` | Spatial-spread bounds, 0.5 C Schmitt hysteresis, RF pause & flapping cap |
| Sliding-window rate estimator | `crates/bedcal-core/src/thermal/rate.rs` | OLS slope + maturity `[0, 1]` filtering 0.5 C quantization noise |
| Physics verification plant | `crates/bedcal-core/src/thermal/sim.rs` | Multi-ambient, draft, thick-mat, StepHold deterministic tests |
| Session orchestration & cleanup | `crates/bedcal-core/src/session.rs` | Live + 40x simulated runs, mag-inversion guard, guaranteed `M104 S0`/`M140 S0` |
| Bambu LAN discovery/TLS/MQTT | `crates/bedcal-core/src/bambu/` | Unconditional LAN IP checks, BBL X.509 verifier, fingerprint pinning, QoS1 heat-off |
| SlimeNRF USB HID & CDC | `crates/bedcal-core/src/{hid,serial}.rs` | 64B/65B framing, `0x0001` vs `0xFF00` preference, DTR+150ms settle, 1200-baud DFU guard |
| Config schema & masking | `crates/bedcal-core/src/{config,masking}.rs` | `[printer]` + `[[printers]]` compat, atomic `0o600` save, credential-free `PrinterView` |
| Loopback Web server & CLI | `crates/bedcal-server/src/{web_server,main}.rs` | Strict `Host` check, 256-bit token auth, `#nsh-params` origin injection, strict CSP, WS auth |
| Desktop native bridge | `ext/bedcal-native/src/lib.rs` | Tokio runtime bridge, engine-thread `Callback::post`, `Drop` shutdown cleanup |
| NSH UI layer & screens | `src/ui/`, `src/components/`, `src/pages/` | Semantic tokens only (`theme.json`); never import `nsh/base` controls in features |

## CONVENTIONS & SAFETY RULES

- **Secrets:** `slime-bed-cal.toml`, `.env*`, and `*.local.toml` contain local credentials. NEVER read, print, copy, stage, or package them. Always pass `SLIME_BED_CAL_CONFIG=/tmp/...` when running `nsh test` or local GUI runs so the repo-root config is never touched.
- **No hardware in tests:** Automated tests and Simulation must never contact real printers, receivers, or non-loopback hosts.
- **Guaranteed heat-off:** Stop, Ctrl-C, window close, negative-temp magnetic disturbance aborts, prolonged stale aborts, and errors must always attempt `M104 S0` and `M140 S0`. `--keep-heat` applies only to clean completion.
- **Firmware limits:** Default end temp is `44.5 °C` (`SlimeVR-Tracker-nRF` T-Cal discards `>= 45.0 °C`), default ramp rate is `0.5 °C/min` (firmware discards `> 2.4 °C/min`), and `1200` baud serial is forbidden to protect receiver USB DFU.
- **Web security:** Bind strictly to `127.0.0.1`, keep exact `Host` validation, keep `X-Slime-Cal-Token` on all `/api/*` reads and writes, keep `style-src 'self'` strict CSP, and never return `access_code` or raw `serial`/`path` over APIs.
- **NSH UI rules:** Keep all colors in `theme.json`, compose features strictly from `src/ui/` + `nsh/base/plot`, never destructure component props, keep `DESIGN.md` Motion Inventory aligned, and keep `README.md` / `README_zh.md` + `src/store/i18n.ts` bilingual.
- **Experimental framing:** Never claim calibration accuracy is proven or production-ready.

## COMMANDS

```bash
# Rust checks (Linux or Windows cargo.exe)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --manifest-path ext/bedcal-native/Cargo.toml --all-targets -- -D warnings

# NSH checks & headless tests (always isolate config path!)
nsh check
nsh build
SLIME_BED_CAL_CONFIG=$(mktemp -u /tmp/bedcal-test-XXXXXX.toml) nsh test App.test.tsx

# Package Web + single-binary server + native desktop
nsh package --target web -o web-dist
cargo build --release -p bedcal-server --features embed-web
nsh package --target linux    # or --target windows on Windows
```
