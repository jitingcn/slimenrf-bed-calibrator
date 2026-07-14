[English](README.md) | [简体中文](README_zh.md)

# SlimeNRF Bed Calibrator

Experimental companion tool for
[SlimeVR-Tracker-nRF](https://github.com/jitingcn/SlimeVR-Tracker-nRF). It uses
a Bambu Lab printer heat bed as a controlled temperature source while reading
tracker temperatures through a compatible
[SlimeVR-Tracker-nRF-Receiver](https://github.com/jitingcn/SlimeVR-Tracker-nRF-Receiver).

## Experimental Status

This project is an experiment. The calibration method's accuracy,
repeatability, and practical usefulness have not yet been established. Do not
rely on it as a production calibration system.

Printer, tracker, and receiver firmware updates may change the interfaces this
tool depends on. Compatibility has not been systematically validated across
Bambu Lab printer models, printer firmware versions, operating systems, or
SlimeNRF firmware revisions.

## Safety

This tool can command a real printer heat bed. Never leave the printer
unattended while it is running, keep the printer's own thermal protections
enabled, and verify on the printer that the bed target returns to 0 °C after
every run. A process crash, power interruption, USB failure, or network loss can
prevent software cleanup from reaching the printer.

Use GUI **Simulation** or CLI `--dry-run` before operating hardware. The
project is not affiliated with or endorsed by Bambu Lab or the SlimeVR project.

## What It Does

- Reads tracker temperatures from the SlimeNRF receiver HID report stream.
- Controls the printer bed over LAN MQTT by sending Bambu `gcode_line` payloads.
- Records calibration samples to CSV.
- Runs an optional final T-Cal stage and sends `send all tcal auto off` to the
  receiver console only when the receiver acknowledges it.

The normal calibration loop discovers the selected trackers, steps through the
requested tracker-temperature targets, waits until every selected tracker is
within tolerance for the configured hold time, and records each received sample.
Adaptive mode raises the bed target gradually according to measured tracker
temperature rise. The optional final stage waits for both the bed and trackers
before asking the receiver to disable automatic T-Cal.

## Requirements and Compatibility

- Python 3.13 or newer and [uv](https://docs.astral.sh/uv/) when running from source.
- A Bambu Lab printer with LAN mode and LAN MQTT access enabled.
- Trackers running a compatible revision of SlimeVR-Tracker-nRF.
- A compatible SlimeVR-Tracker-nRF-Receiver exposing USB HID VID:PID
  `1209:7690`.
- Receiver CDC serial access when the optional final T-Cal stop stage is enabled.
- A trusted private LAN. Automatic discovery intentionally rejects public
  addresses.

Development and hardware testing currently focus on Linux. Windows binaries are
built in CI, but Windows and macOS hardware compatibility is not yet
systematically validated. Please report successful configurations and failures
with exact model and firmware revisions.

## Installation

### Standalone binaries

GitHub Actions builds two executables for both Linux x86_64 and Windows x86_64:

- `slime-bed-cal`: command-line interface.
- `slime-bed-cal-gui`: local browser-based graphical interface.

Download the matching artifact from a GitHub Actions run and extract it. Linux
artifact downloads may need their executable bit restored:

```bash
chmod +x slime-bed-cal slime-bed-cal-gui
```

The binaries are unsigned experimental builds. Windows SmartScreen or endpoint
security software may therefore require an explicit local approval.

### Run from source

```bash
uv sync --all-groups
```

### Linux HID access

Install a udev rule so the desktop user can open the receiver without running
the complete application as root:

```bash
echo 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="7690", TAG+="uaccess"' \
  | sudo tee /etc/udev/rules.d/99-slimevr-receiver.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and reconnect the receiver after installing the rule. Distribution
policies differ; systems without `uaccess` support may need a local
`GROUP="plugdev", MODE="0660"` rule instead.

## Graphical Interface

Start the local GUI:

```bash
uv run slime-bed-cal-gui
```

The tool opens a browser window automatically. It listens only on
`127.0.0.1`; if the browser does not open, use the URL printed in the terminal.
Every hardware-changing API call also requires the random session token embedded
in that local page.

Use the compact `EN` / `中文` button in the header to switch the complete
interface between English and Simplified Chinese. The choice is stored in the
current browser, and switching languages does not interrupt an active hardware
task.

The normal workflow is:

1. Add a printer, give it a name, and enter its LAN access code.
2. Leave the IP address empty for automatic LAN discovery, or enter it when the
   network contains multiple printers.
3. Use **Detect printer** and **Read trackers** to verify both devices.
4. Set the temperature range and hold time, then start calibration.

The printer serial remains optional and is detected automatically. Bambu LAN
self-signed certificates are accepted by default; enable public CA verification
only for an endpoint with a certificate chain trusted by the computer. Multiple
saved printers appear in the device selector.

During a run, conflicting controls are locked and **Stop and turn off bed**
remains available. Stop requests are cooperative: the active read loop exits,
then the existing cleanup path turns off the bed and closes MQTT before the GUI
reports that the task stopped.

**Simulation** runs the complete GUI calibration flow with a dry-run printer and
simulated tracker temperatures. It shortens waiting stages and does not contact
the printer or receiver or write the configured CSV, so it can be used to
preview start, progress, stop, and cleanup behavior before working with
hardware. The CLI keeps its existing printer-only `--dry-run` behavior.

The GUI reads and writes the same `slime-bed-cal.toml` used by the CLI. To use a
different file or avoid opening a browser automatically:

```bash
uv run slime-bed-cal-gui --config slime-bed-cal.workshop.local.toml
uv run slime-bed-cal-gui --no-browser
```

## Command Line Interface

Read tracker temperatures:

```bash
uv run slime-bed-cal --mode read-temp
```

Run calibration:

```bash
BAMBU_ACCESS_CODE=DUMMY_ACCESS_CODE \
  uv run slime-bed-cal --mode calibrate --csv-path temp_cal.csv
```

The value above is a placeholder. Replace it with your printer's LAN access code.

For repeated use, keep printer settings in a local config file:

```bash
cp slime-bed-cal.example.toml slime-bed-cal.toml
```

`slime-bed-cal.toml`, `slime-bed-cal*.local.toml`, and `.env*` are
gitignored. They may contain credentials and must not be committed. Fill the
default file with your local printer settings:

```toml
[printer]
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
# serial is optional; the CLI detects it from the printer TLS certificate.
```

Then run without repeating printer credentials:

```bash
uv run slime-bed-cal --mode printer-status
```

For multiple printers, use `[[printers]]` and give each printer an `id`, a
`name`, or both:

```toml
[[printers]]
id = "left-bed"
name = "Left Bambu"
host = "192.168.1.123"
access_code = "DUMMY_LEFT_ACCESS_CODE"

[[printers]]
id = "right-bed"
name = "Right Bambu"
host = "192.168.1.124"
access_code = "DUMMY_RIGHT_ACCESS_CODE"
```

Select one by id or name:

```bash
uv run slime-bed-cal --mode printer-status --printer-id left-bed
uv run slime-bed-cal --mode printer-status --printer-name "Right Bambu"
```

If the config contains multiple printers and no printer is selected, the CLI
stops before MQTT auth and asks for `--printer-id` or `--printer-name`.

Command line options and `BAMBU_*` environment variables override the config
file. Use `--config other-file.toml` to load a different config path.

When `BAMBU_HOST` / `--host` is omitted, the CLI searches the private local IPv4
network for Bambu printers. If exactly one printer is found, both host and
serial are selected automatically. If multiple printers are found, pass the host
manually:

```bash
uv run slime-bed-cal --mode printer-status \
  --host 192.168.1.123 \
  --access-code DUMMY_ACCESS_CODE
```

When a host is known but `BAMBU_SERIAL` / `--serial` is omitted, the printer
serial is auto-detected from the printer's MQTT TLS certificate. UDP LAN
discovery is used as a fallback. Pass the serial manually only when both serial
detection methods are blocked:

```bash
BAMBU_SERIAL=DUMMY_PRINTER_SERIAL
```

The serial is still needed internally because the printer LAN MQTT topics include
it: `device/<serial>/request` and `device/<serial>/report`.

For stronger LAN identity checking, pin the printer certificate fingerprint.
This is optional for the default trusted-LAN workflow; with `tls_fingerprint`,
the serial can still be auto-detected:

```toml
[printer]
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
tls_fingerprint = "DUMMY_SHA256_CERT_FINGERPRINT"
```

Most Bambu LAN MQTT endpoints present a printer-local self-signed certificate.
That is normal for this workflow: the connection is still TLS-encrypted, but the
certificate is not chained to a public CA, so normal CA verification fails. The
CLI therefore accepts these printer-local certificates by default for trusted
private LAN use.

The default self-signed mode is still bounded before MQTT authentication: the
host must resolve only to private or link-local LAN addresses, the TLS
certificate must look like a Bambu printer certificate, the MQTT connection uses
the already-validated numeric LAN address, and the certificate subject serial
must match the configured or auto-detected serial. If `tls_fingerprint` is set,
the certificate fingerprint must also match. Use `--verify-tls` or
`insecure_tls = false` only if your printer endpoint has a certificate chain your
machine can verify.

Check LAN printer discovery without changing bed temperature:

```bash
uv run slime-bed-cal --mode printer-status \
  --access-code DUMMY_ACCESS_CODE
```

On a network with multiple printers this command should stop before MQTT status
reads and ask for `BAMBU_HOST` / `--host`.

Check one printer explicitly without changing bed temperature:

```bash
uv run slime-bed-cal --mode printer-status \
  --host 192.168.1.123 \
  --access-code DUMMY_ACCESS_CODE
```

Dry-run the printer MQTT side without touching hardware:

```bash
uv run slime-bed-cal --mode printer-status \
  --access-code DUMMY_ACCESS_CODE --dry-run
uv run slime-bed-cal --mode set-bed \
  --access-code DUMMY_ACCESS_CODE --dry-run --set-bed-temp 41
uv run slime-bed-cal --mode ramp \
  --access-code DUMMY_ACCESS_CODE --dry-run \
  --start-temp 25 --end-temp 45
```

## CSV Output

Calibration refuses to overwrite an existing CSV file. Each row contains:

| Column | Meaning |
| --- | --- |
| `elapsed_s` | Monotonic seconds since the calibration run started |
| `target_c` | Current tracker-temperature target |
| `tracker_id` | Receiver-assigned tracker ID |
| `temp_c` | Decoded tracker temperature in degrees Celsius |
| `packet_type` | SlimeNRF HID packet type |
| `raw_temp` | Raw encoded tracker temperature byte |
| `rssi` | Raw receiver RSSI field |

The CSV is experimental measurement data, not proof that a tracker temperature
model is accurate. Compare repeated heating and cooling runs before drawing
conclusions, and record the tracker, receiver, and printer firmware revisions
alongside the file.

## Security and Privacy

- The GUI binds only to `127.0.0.1` and protects API calls with a random
  per-process session token.
- Printer LAN access codes are stored locally in TOML and are never returned by
  the GUI API.
- Logs mask known printer and receiver serial values, but review logs before
  sharing them because local network details may still be operationally
  sensitive.
- Self-signed Bambu printer certificates are accepted only for validated private
  or link-local targets. Configure a certificate fingerprint when stronger LAN
  identity checking is required.

Report security problems according to [SECURITY.md](SECURITY.md).

## Development

```bash
uv sync --all-groups
uv run python -m pytest
uv run ruff check .
uv run ruff format --check .
uv run basedpyright
uv build
uv run pyinstaller --clean --noconfirm slime-bed-cal.spec
```

The PyInstaller spec builds both `slime-bed-cal` and
`slime-bed-cal-gui`. GitHub Actions runs the same spec on Linux and Windows
and uploads the two executables as a platform-specific artifact.
Linux binary builds additionally require `patchelf`; the spec clears an
executable-stack marker from the bundled Python shared library so the resulting
binary can start on hardened kernels.

See [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Bug reports
should include the operating system and exact printer, tracker, and receiver
firmware revisions, with credentials and device identifiers removed.

## License

Licensed under the [MIT License](LICENSE).
