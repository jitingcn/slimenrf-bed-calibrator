# TEST KNOWLEDGE BASE

## LAYOUT

- Flat pytest suite: one `test_<module>.py` beside each domain concern.
- No `conftest.py`, custom fixture plugin, marker taxonomy, snapshot store, or fixture-data directory.
- Keep focused tests in the matching existing file; create a new file only for a new production boundary.
- `test_cli.py` currently exercises `printer.py` target resolution, not Typer dispatch.

## COVERAGE MAP

| Area | Tests | Focus |
| --- | --- | --- |
| Config | `test_app_config*.py` | TOML precedence, selection, migration, mode `0600` |
| Bambu transport | `test_bambu_mqtt.py` | payloads, QoS, TLS gate, safe limits, shutdown |
| Discovery/security | `test_bambu_discovery.py`, `test_bambu_scan.py`, `test_bambu_security.py` | SSDP/TLS parsing, LAN pinning, bounded scan |
| Calibration | `test_calibration.py`, `test_final_stage.py`, `test_cancellation.py` | readiness, adaptive step, cancellation cleanup |
| Hardware parsers | `test_hid_temperature.py`, `test_receiver_serial.py` | HID packet decoding, masking, mandatory ACK |
| Orchestration | `test_runner.py`, `test_ramp.py` | call order, injected sleeps, close/heat-off |
| Local GUI | `test_gui_app.py` | session gate, API secrecy, dry-run task lifecycle |
| Packaging/docs | `test_smoke_binaries.py`, `test_release_docs.py` | smoke command construction, bilingual links |

## FIXTURES AND FAKES

- Prefer pytest built-ins `tmp_path` and `monkeypatch`; type fixture parameters explicitly.
- Keep small protocol-compatible fakes local to their test module.
- Record calls in typed lists; assert exact order when cleanup or safety depends on order.
- Inject sleeper/cancel/stage callbacks; never make unit tests wait for real calibration intervals.
- Inline compact MQTT JSON, SSDP bytes, HID reports, and TOML text near the assertion.
- Generate disposable TLS certificates in memory; never add private keys or credential fixtures.
- Prefer a fail-fast sentinel fake when an operation must not occur.

## HARDWARE ISOLATION

- Automated tests must not contact a printer, receiver, broker, serial port, or non-loopback host.
- Patch DNS, TLS probes, MQTT construction, discovery, HID open, serial adapters, and subprocesses at their use site.
- Loopback UDP sockets are acceptable only for local datagram behavior; bind ephemeral ports and always close them.
- GUI simulation must use `SimulatedTemperatureReader`; assert `SlimeHidTempReader.open` remains untouched.
- CLI `--dry-run` alone does not guarantee HID isolation during calibration; replace/inject the reader in tests.
- Use `DUMMY_*` credentials and reserved documentation addresses; never read local TOML or environment secrets.

## SAFETY AND PRIVACY ASSERTIONS

- Every cancellation/error path: prove heat-off attempt and resource close, including secondary cleanup failures.
- Receiver T-Cal stop: cover accepted ACK, explicit rejection, and missing ACK as distinct outcomes.
- Assert full printer/receiver serials, access codes, fingerprints, local addresses, and HID paths are absent from output.
- GUI validation and malformed-config responses must never echo stored or submitted access codes.
- Preserve warning-as-error behavior; do not suppress warnings to make tests pass.

## UI AND BINARY BOUNDARIES

- FastAPI `TestClient` verifies routes, session header, response bodies, static asset serving, and background task state.
- Poll threaded task state with a short monotonic deadline; never use an unbounded wait.
- `TestClient` string assertions are not browser proof. UI/layout/i18n interaction changes require real Chromium checks.
- Unit-test `scripts/smoke_binaries.py` by intercepting subprocess execution.
- Release proof must also build PyInstaller artifacts and execute the real CLI/GUI smoke on the target OS.

## COMMANDS

```bash
# Focused
uv run python -m pytest tests/test_runner.py -q
uv run python -m pytest tests/test_gui_app.py -q

# Safety-focused group
uv run python -m pytest tests/test_cancellation.py tests/test_receiver_serial.py tests/test_bambu_mqtt.py -q
```

- After focused proof, run the root AGENTS quality/build gates; packaging proof stays at repository scope.
- Coverage has branch/source configuration but no CI threshold; do not claim a coverage percentage without an explicit `--cov` run.
