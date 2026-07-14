from __future__ import annotations

import re
import time
from pathlib import Path
from threading import Event

import pytest
from fastapi.testclient import TestClient

from slimenrf_bed_cal.gui_app import SESSION_HEADER, create_gui_app
from slimenrf_bed_cal.hid_temperature import HidOpenError

SESSION_PATTERN = re.compile(r'<meta name="slime-cal-session" content="([^"]+)">')


def _session_headers(client: TestClient) -> dict[str, str]:
    response = client.get("/")
    assert response.status_code == 200
    match = SESSION_PATTERN.search(response.text)
    assert match is not None
    return {SESSION_HEADER: match.group(1)}


def test_gui_api_rejects_request_without_local_session(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        response = client.get("/api/bootstrap")

    assert response.status_code == 403


def test_gui_uses_bound_inline_validation_without_native_popovers(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        page_response = client.get("/")
        script_response = client.get("/static/app.js")

    assert page_response.status_code == 200
    assert 'id="end-temp"' in page_response.text
    assert 'aria-describedby="end-temp-error"' in page_response.text
    assert 'id="end-temp-error"' in page_response.text
    assert ".reportValidity()" not in script_response.text


def test_gui_serves_modular_frontend_assets(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        page_response = client.get("/")
        dom_response = client.get("/static/dom.js")
        run_view_response = client.get("/static/run_view.js")

    assert 'type="module"' in page_response.text
    assert dom_response.status_code == 200
    assert run_view_response.status_code == 200


def test_gui_serves_complete_bilingual_frontend_assets(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        page_response = client.get("/")
        translations_response = client.get("/static/i18n.js")

    assert 'id="language-toggle"' in page_response.text
    assert 'data-i18n="device.printer"' in page_response.text
    assert translations_response.status_code == 200
    assert '"zh-CN"' in translations_response.text
    assert '"en"' in translations_response.text


def test_gui_does_not_serve_internal_component_showcase(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        response = client.get("/showcase")

    assert response.status_code == 404


def test_gui_can_save_printer_without_returning_access_code(tmp_path: Path) -> None:
    config_path = tmp_path / "config.toml"
    app = create_gui_app(config_path)

    with TestClient(app) as client:
        headers = _session_headers(client)
        response = client.post(
            "/api/printers",
            headers=headers,
            json={
                "id": "left-bed",
                "name": "Left Bambu",
                "access_code": "DUMMY_ACCESS_CODE",
                "port": 8883,
                "verify_tls": False,
            },
        )

    assert response.status_code == 200
    assert response.json() == [
        {
            "selector": "left-bed",
            "id": "left-bed",
            "name": "Left Bambu",
            "host": None,
            "port": 8883,
            "has_access_code": True,
            "verify_tls": False,
            "tls_fingerprint": None,
        }
    ]
    assert "DUMMY_ACCESS_CODE" not in response.text
    assert "DUMMY_ACCESS_CODE" in config_path.read_text(encoding="utf-8")


def test_gui_validation_error_does_not_return_access_code(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        response = client.post(
            "/api/printers",
            headers=_session_headers(client),
            json={"access_code": "DUMMY_ACCESS_CODE"},
        )

    assert response.status_code == 422
    assert "DUMMY_ACCESS_CODE" not in response.text


def test_gui_malformed_config_error_does_not_return_access_code(tmp_path: Path) -> None:
    config_path = tmp_path / "config.toml"
    config_path.write_text(
        '[[printers]]\nid = "test-bed"\naccess_code = ["DUMMY_ACCESS_CODE"]\n',
        encoding="utf-8",
    )
    app = create_gui_app(config_path)

    with TestClient(app) as client:
        response = client.get("/api/bootstrap", headers=_session_headers(client))

    assert response.status_code == 400
    assert "DUMMY_ACCESS_CODE" not in response.text


def test_gui_dry_run_receiver_check_does_not_open_hardware(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    hardware_opened = Event()

    def reject_hardware_open() -> None:
        hardware_opened.set()
        raise HidOpenError("dry run touched HID")

    monkeypatch.setattr("slimenrf_bed_cal.gui_tasks.SlimeHidTempReader.open", reject_hardware_open)
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        headers = _session_headers(client)
        response = client.post(
            "/api/run/start",
            headers=headers,
            json={"action": "read-temp", "dry_run": True, "read_seconds": 1},
        )
        snapshot = response.json()
        deadline = time.monotonic() + 2.0
        while snapshot["status"] == "running" and time.monotonic() < deadline:
            snapshot = client.get("/api/run", headers=headers).json()

    assert response.status_code == 200
    assert snapshot["status"] == "succeeded"
    assert not hardware_opened.is_set()


def test_gui_dry_run_printer_status_completes(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        headers = _session_headers(client)
        save_response = client.post(
            "/api/printers",
            headers=headers,
            json={"id": "test-bed", "access_code": "DUMMY_ACCESS_CODE", "port": 8883, "verify_tls": False},
        )
        assert save_response.status_code == 200
        start_response = client.post(
            "/api/run/start",
            headers=headers,
            json={"action": "printer-status", "printer_selector": "test-bed", "dry_run": True},
        )
        assert start_response.status_code == 200
        snapshot = start_response.json()
        deadline = time.monotonic() + 2.0
        while snapshot["status"] == "running" and time.monotonic() < deadline:
            snapshot = client.get("/api/run", headers=headers).json()

    assert snapshot["status"] == "succeeded"
    assert snapshot["message"] == "打印机连接正常"
    assert any("DRY CONNECT" in line for line in snapshot["logs"])


def test_gui_simulated_calibration_can_stop_after_connect_and_cleanup(tmp_path: Path) -> None:
    app = create_gui_app(tmp_path / "config.toml")

    with TestClient(app) as client:
        headers = _session_headers(client)
        save_response = client.post(
            "/api/printers",
            headers=headers,
            json={"id": "test-bed", "access_code": "DUMMY_ACCESS_CODE", "port": 8883, "verify_tls": False},
        )
        assert save_response.status_code == 200
        start_response = client.post(
            "/api/run/start",
            headers=headers,
            json={"action": "calibrate", "printer_selector": "test-bed", "dry_run": True},
        )
        assert start_response.status_code == 200
        snapshot = start_response.json()
        connected_deadline = time.monotonic() + 3.0
        while not any("DRY CONNECT" in line for line in snapshot["logs"]) and time.monotonic() < connected_deadline:
            snapshot = client.get("/api/run", headers=headers).json()
        assert snapshot["status"] == "running"
        stop_response = client.post("/api/run/stop", headers=headers)
        assert stop_response.status_code == 200
        assert stop_response.json()["status"] == "stopping"
        stopped_deadline = time.monotonic() + 2.0
        snapshot = stop_response.json()
        while snapshot["status"] == "stopping" and time.monotonic() < stopped_deadline:
            snapshot = client.get("/api/run", headers=headers).json()

    assert snapshot["status"] == "cancelled"
    assert snapshot["message"] == "已停止, 热床已关闭"
    assert any("turning printer heat off" in line for line in snapshot["logs"])
