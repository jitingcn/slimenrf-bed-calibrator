# SLIMENRF BED CALIBRATOR PACKAGE

## ARCHITECTURE FLOW

- Printer config: `app_config.load_app_config` -> `merge_printer_config` -> `PrinterRuntimeConfig` -> `printer.build_printer` -> `bambu.BambuBedClient`.
- Run config: GUI `StartRunRequest` -> `gui_task_support.build_gui_run_config` -> `config.build_run_config` -> immutable `RunConfig`; CLI joins at `build_run_config`.
- No `CalibrationRunner` class. `runner.run_calibration` is the orchestration seam.
- Calibration: discover HID temperatures -> choose `initial_target` -> open CSV -> MQTT connect -> per-degree `wait_for_target` -> `wait_for_final_stage` -> receiver T-Cal stop -> heat-off cleanup.
- HID boundary: `TemperatureReader` protocol; hardware via `SlimeHidTempReader`, dry-run via `SimulatedTemperatureReader`.
- Bambu boundary: `BambuBedClient`; MQTT commands and reports stay out of calibration policy modules.
- Receiver boundary: `receiver_serial.send_receiver_command`; final `send all tcal auto off` requires an explicit positive ACK.
- GUI boundary: `gui_app.create_gui_app` owns one `GuiRunManager`; start/stop/status routes only translate API requests to manager operations.

## MODULE NAVIGATION

| Concern | Module / symbol |
| --- | --- |
| TOML parsing, printer selection, secret-safe errors | `app_config.py` |
| Typed run assembly and defaults | `config.build_run_config`, `RunConfig` |
| Printer discovery and client construction | `printer.build_printer` |
| MQTT lifecycle, G-code, report callbacks | `bambu.BambuBedClient` |
| HID selection, packet decoding, temperature samples | `hid_temperature.py` |
| Target readiness and adaptive bed lead | `calibration.wait_for_target` |
| Final bed/tracker hold gate | `final_stage.wait_for_final_stage` |
| CDC command acceptance and ACK policy | `receiver_serial.py` |
| End-to-end calibration ownership | `runner.run_calibration` |
| GUI worker state and log capture | `gui_tasks.GuiRunManager` |
| Loopback FastAPI routes and session token | `gui_app.create_gui_app` |

## THREADING AND CANCELLATION

- `GuiRunManager.start` permits one RUNNING/STOPPING task; launches daemon thread `slime-bed-cal-task`.
- Manager lock protects status, timestamps, stage fields, and the bounded 400-line log deque.
- Stop is cooperative: set STOPPING + cancellation `Event`, then return immediately; never claim synchronous shutdown.
- Cancellation checks live in HID discovery, target wait, final-stage wait, and stage boundaries; preserve them in new loops.
- HID reads block up to 500 ms. MQTT CONNACK wait, printer status wait, and serial response window do not poll cancellation.
- `shutdown(timeout_s=5)` sets cancellation and bounded-joins; it does not forcibly terminate the daemon worker.
- Paho owns a separate network thread; callbacks update `latest_print` and feed the same GUI log writer.

## RESOURCE AND SAFETY INVARIANTS

- READ_TEMP and CALIBRATE must close every opened temperature reader in `finally`.
- Once MQTT is connected and `turn_off` is true, every success, cancellation, serial failure, and exception path must attempt heat-off before completion.
- Keep MQTT close nested behind heat-off cleanup so a heat-off error still stops the Paho loop.
- `turn_off_heat` must attempt both nozzle-zero and bed-zero commands; aggregate failures instead of short-circuiting.
- Keep CSV, HID, serial, and MQTT ownership local to their current layers; do not make GUI routes close hardware directly.
- Do not insert fallible cleanup ahead of the heat-off attempt; safety cleanup has priority over reporting/secondary resource cleanup.
- Reject receiver error markers and silent/no-ACK output. Never downgrade final T-Cal stop failure to a warning.
- Keep GUI loopback-only, token-protected, dry-run free of HID/serial access, HID identifiers masked, and config validation messages free of submitted secrets.

## TARGETED VALIDATION

```bash
uv run pytest tests/test_cancellation.py tests/test_receiver_serial.py tests/test_bambu_mqtt.py tests/test_gui_app.py
uv run pytest tests/test_bambu_security.py tests/test_cli.py
```

- After focused proof, run the root AGENTS quality chain.
- Cancellation changes: prove heat-off and close after cancellation, including failure paths.
- Receiver changes: prove explicit ACK accepted; rejection and no response raise `ReceiverSerialError`.
- GUI changes: prove tokenless mutation is 403, lifespan calls shutdown, and dry-run avoids hardware.
