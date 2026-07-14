# PROJECT KNOWLEDGE BASE

**Generated:** 2026-07-14
**Repository:** `/home/jiting/Projects/smolslime/slimenrf-bed-calibrator`
**Branch:** `main`

## OVERVIEW

Experimental Python 3.13 companion for `jitingcn/SlimeVR-Tracker-nRF`. It uses a Bambu Lab heat bed as a temperature source, reads tracker temperatures through a SlimeNRF receiver, and exposes the same calibration domain through a Typer CLI and loopback FastAPI GUI. Packaging uses Hatch/uv and PyInstaller; the browser layer is native HTML/CSS/ES modules with no Node build.

## STRUCTURE

```text
slimenrf-bed-calibrator/
|-- src/slimenrf_bed_cal/       # Python application and hardware domain
|   `-- static/                  # Embedded local web GUI; no frontend bundler
|-- tests/                       # Flat pytest suite mirroring domain modules
|-- scripts/smoke_binaries.py    # Runs packaged CLI/GUI entry-point smoke checks
|-- slime-bed-cal.spec           # Two one-file PyInstaller executables
|-- slime-bed-cal.example.toml   # Redacted multi-printer example
|-- DESIGN.md                    # Binding GUI design/accessibility contract
|-- README.md / README_zh.md     # User-facing bilingual documentation
|-- pyproject.toml / uv.lock     # Python metadata, strict tools, locked deps
`-- .github/workflows/ci.yml     # Linux/Windows quality and binary matrix
```

## WHERE TO LOOK

| Task | Location | Notes |
| --- | --- | --- |
| CLI options and dispatch | `src/slimenrf_bed_cal/cli.py` | Five modes; funnels into shared runners |
| GUI process startup | `src/slimenrf_bed_cal/gui.py` | Must remain loopback-only |
| GUI API/security boundary | `src/slimenrf_bed_cal/gui_app.py` | Session token, CSP, no-store, routes |
| Background GUI task state | `src/slimenrf_bed_cal/gui_tasks.py` | One cooperative-cancellation worker |
| Calibration orchestration | `src/slimenrf_bed_cal/runner.py` | Shared by CLI and GUI; owns final cleanup |
| Temperature control loop | `src/slimenrf_bed_cal/calibration.py` | Tracker readiness and adaptive bed logic |
| Final T-Cal stage | `src/slimenrf_bed_cal/final_stage.py` | Final stability gate before receiver command |
| Receiver command/ACK | `src/slimenrf_bed_cal/receiver_serial.py` | Missing or negative ACK is failure |
| Bambu MQTT/TLS | `src/slimenrf_bed_cal/bambu*.py`, `printer.py` | Discovery, LAN safety, pinning, masking |
| Tracker temperature HID | `src/slimenrf_bed_cal/hid_temperature.py` | Real reader plus testable protocols |
| Config schema/persistence | `src/slimenrf_bed_cal/app_config*.py` | Legacy `[printer]` plus `[[printers]]` |
| GUI behavior and visuals | `src/slimenrf_bed_cal/static/`, `DESIGN.md` | Child AGENTS has i18n/UI rules |
| Hardware-isolated tests | `tests/` | Child AGENTS maps fakes and coverage |
| Binary build | `slime-bed-cal.spec`, `.github/workflows/ci.yml` | Linux requires `patchelf` |

## CODE MAP

| Symbol | Type | Location | Role |
| --- | --- | --- | --- |
| `cli.run` | entry point | `cli.py` | Installed `slime-bed-cal` command |
| `gui.run` | entry point | `gui.py` | Installed `slime-bed-cal-gui` command |
| `create_gui_app` | factory | `gui_app.py` | Creates protected FastAPI application |
| `GuiRunManager` | state owner | `gui_tasks.py` | Serializes GUI hardware work and logs |
| `run_calibration` | orchestrator | `runner.py` | Shared full calibration lifecycle |
| `wait_for_target` | control loop | `calibration.py` | Holds tracker temperatures and adjusts bed |
| `BambuBedClient` | adapter | `bambu.py` | MQTT connection, commands, status, cleanup |
| `TemperatureReader` | protocol | `hid_temperature.py` | Boundary for real or simulated tracker input |
| `build_printer` | factory | `printer.py` | Resolves config/discovery into a bed client |
| `build_run_config` | parser | `config.py` | Typed calibration runtime configuration |
| `send_receiver_command` | boundary | `receiver_serial.py` | CDC command with mandatory ACK |

Codegraph is indexed at the parent `smolslime` workspace, so broad queries may
return firmware/vendor symbols. Pin queries to `slimenrf-bed-calibrator/...` and
exact symbol names. The configured Python LSP currently does not support document
symbols; use codegraph plus the strict type checker when mapping this project.

## CONVENTIONS

- Run every Python/tool command through `uv`; Python `>=3.13` is required.
- `src` layout: installed imports are `slimenrf_bed_cal.*`; do not add root-path
  import workarounds.
- CLI and GUI are surfaces over one domain path. Put hardware behavior in the
  typed Python modules and keep both surfaces routed through `runner.py`.
- Pydantic models parse external configuration and API payloads. Internal hardware
  boundaries use small protocols and frozen dataclasses.
- Config precedence is explicit CLI/env override, selected TOML printer, then
  runtime defaults. Avoid mixing legacy `[printer]` with `[[printers]]`.
- `slime-bed-cal.toml`, `.env*`, and `*.local.toml` are sensitive local inputs.
  Never print, inspect in reports, stage, package, or copy their values.
- Logs and errors must mask access codes, full serials, certificate fingerprints,
  local IPs, and HID paths before reaching console, GUI, tests, or issue text.
- English and Chinese user documentation are peers. User-visible behavior changes
  normally require both `README.md` and `README_zh.md` updates.

## ANTI-PATTERNS (THIS PROJECT)

- Never let automated tests, dry-run smoke, or simulation contact a real printer,
  receiver, MQTT broker, or non-loopback service.
- Never weaken heat-off cleanup. Cancellation, serial rejection, MQTT errors, and
  ordinary exceptions must still attempt bed/nozzle off and close resources.
- Never treat receiver silence, `Unknown command`, or arbitrary output as a T-Cal
  stop acknowledgement.
- Never bind the GUI beyond `127.0.0.1`, remove its random session header, expose
  API docs, or relax CSP/no-store without an explicit security redesign.
- Never return or render stored `access_code` values. An empty edit value means
  preserve the existing credential.
- Do not duplicate calibration logic in `cli.py`, `gui_tasks.py`, or JavaScript.
- Do not add a frontend toolchain for the embedded GUI unless the packaging and
  no-build runtime contract is deliberately replaced.
- Do not claim the calibration method is proven or production-ready; usefulness,
  repeatability, and accuracy remain experimental.

## COMMANDS

```bash
uv sync --locked --all-groups
uv run ruff check .
uv run ruff format --check .
uv run basedpyright
uv run python -m pytest
uv build

# Local entry points
uv run slime-bed-cal --help
uv run slime-bed-cal-gui --no-browser

# Native binaries; Linux additionally needs patchelf
uv run pyinstaller --clean --noconfirm slime-bed-cal.spec
uv run python scripts/smoke_binaries.py dist/<artifact-name>
```

## VERIFICATION BY CHANGE

| Change | Minimum proof |
| --- | --- |
| Domain/config/hardware | Focused pytest + full quality chain |
| Cancellation/cleanup | Failure-path test proving heat-off and close ordering |
| Receiver command | Positive ACK, negative response, and missing-ACK tests |
| GUI API | `tests/test_gui_app.py`; assert secrets are absent from responses |
| Static GUI | Real Chromium interaction in both languages and responsive widths |
| Packaging | Build current spec, run binary smoke, inspect artifact contents |
| CI | `actionlint .github/workflows/ci.yml` when available |

## NOTES

- CI uploads temporary 14-day Linux/Windows artifacts, not GitHub Releases or
  PyPI distributions. `uv build` output from the quality job is not uploaded.
- The PyInstaller spec creates two console one-file executables; only the GUI
  analysis collects `static/*`. Keep new static assets inside that directory.
- Linux packaging copies and clears the executable-stack flag on bundled
  `libpython`; missing `patchelf` or missing collected `libpython` is a hard error.
- CLI `--dry-run` simulates the printer but may still read real HID during
  calibration. GUI Simulation is the fully isolated operator path.
- Real-hardware validation must name the tested printer/receiver path without
  credentials and explicitly confirm that the bed target returned to `0 °C`.
