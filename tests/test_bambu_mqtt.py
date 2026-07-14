from __future__ import annotations

import json
from dataclasses import dataclass
from io import StringIO
from typing import override

import paho.mqtt.client as mqtt
import pytest
from rich.console import Console

from slimenrf_bed_cal import bambu
from slimenrf_bed_cal.bambu import (
    BambuBedClient,
    BambuMqttError,
    BambuSettings,
    PublishResult,
    display_report_topic,
    display_request_topic,
    gcode_payload,
    report_summary,
    request_topic,
    safe_bed_gcode,
)
from slimenrf_bed_cal.bambu_masking import mask_serial
from slimenrf_bed_cal.bambu_security import BambuTargetError
from slimenrf_bed_cal.json_types import JsonObject


@dataclass(frozen=True, slots=True)
class FakePublishInfo:
    rc: int
    published: bool

    def wait_for_publish(self, timeout: int) -> None:
        _ = timeout

    def is_published(self) -> bool:
        return self.published


class FakeMqttClient:
    def __init__(self, info: FakePublishInfo) -> None:
        self.info: FakePublishInfo = info

    def publish(self, topic: str, payload: str, qos: int) -> PublishResult:
        _ = topic
        _ = payload
        _ = qos
        return self.info


class FakePahoConnectClient:
    def __init__(self) -> None:
        self.username: str | None = None
        self.password: str | None = None
        self.connected_host: str | None = None
        self.connected_port: int | None = None

    def username_pw_set(self, username: str, password: str) -> None:
        self.username = username
        self.password = password

    def tls_set(self, cert_reqs: int | None = None) -> None:
        _ = cert_reqs

    def tls_insecure_set(self, value: bool) -> None:
        _ = value

    def connect(self, host: str, port: int, keepalive: int) -> int:
        _ = keepalive
        self.connected_host = host
        self.connected_port = port
        raise OSError("stop after connect host capture")

    def loop_start(self) -> int:
        return 0

    def disconnect(self) -> int:
        return 0

    def loop_stop(self) -> int:
        return 0


class FailingHeatOffClient(BambuBedClient):
    def __init__(self) -> None:
        super().__init__(BambuSettings("printer.local", "ABC123", "code", dry_run=True), Console(file=StringIO()))
        self.published: list[str] = []

    @override
    def publish(self, payload: JsonObject) -> None:
        text = json.dumps(payload)
        self.published.append(text)
        if "M104 S0" in text:
            raise BambuMqttError("publish", "nozzle off failed")


def test_gcode_payload_when_bed_target_requested() -> None:
    payload = gcode_payload("M140 S42", sequence_id="seq-1")

    assert payload == {
        "print": {
            "command": "gcode_line",
            "param": "M140 S42",
            "sequence_id": "seq-1",
        }
    }


def test_report_summary_when_print_report_contains_temperatures() -> None:
    raw = json.dumps(
        {
            "print": {
                "gcode_state": "RUNNING",
                "bed_temper": "41.6",
                "bed_target_temper": 42,
                "ignored": "value",
            }
        }
    ).encode()

    assert report_summary(raw) == {"gcode_state": "RUNNING", "bed_temper": "41.6", "bed_target_temper": 42}


def test_request_topic_when_settings_have_serial() -> None:
    settings = BambuSettings(host="printer.local", serial="ABC123", access_code="code")

    assert request_topic(settings) == "device/ABC123/request"


def test_display_topics_when_settings_have_serial_masks_serial() -> None:
    settings = BambuSettings(host="printer.local", serial="DUMMYPRINTER001", access_code="code")

    assert mask_serial(settings.serial) == "DUMM...R001"
    assert display_request_topic(settings) == "device/DUMM...R001/request"
    assert display_report_topic(settings) == "device/DUMM...R001/report"


def test_publish_when_logging_topic_masks_serial() -> None:
    output = StringIO()
    client = BambuBedClient(
        BambuSettings("printer.local", "DUMMYPRINTER001", "code", dry_run=True),
        Console(file=output),
    )

    client.publish(gcode_payload("M140 S41", sequence_id="seq-1"))

    text = output.getvalue()
    assert "device/DUMM...R001/request" in text
    assert "DUMMYPRINTER001" not in text


def test_bambu_settings_defaults_to_allowing_lan_self_signed_tls() -> None:
    settings = BambuSettings(host="printer.local", serial="ABC123", access_code="code")

    assert settings.insecure_tls is True


def test_connect_when_default_self_signed_target_validation_fails_does_not_send_credentials(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def fail_validation(
        host: str,
        port: int,
        serial: str,
        *,
        fingerprint_sha256: str | None,
    ) -> str:
        _ = host
        _ = port
        _ = serial
        _ = fingerprint_sha256
        raise BambuTargetError("target rejected")

    monkeypatch.setattr(bambu, "validate_self_signed_bambu_target", fail_validation)
    client = BambuBedClient(BambuSettings("printer.local", "ABC123", "code"), Console(file=StringIO()))

    with pytest.raises(BambuMqttError, match="target rejected"):
        client.connect()


def test_connect_when_default_self_signed_validation_succeeds_uses_pinned_host(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    fake_client = FakePahoConnectClient()

    def fake_validation(
        host: str,
        port: int,
        serial: str,
        *,
        fingerprint_sha256: str | None,
    ) -> str:
        _ = host
        _ = port
        _ = serial
        _ = fingerprint_sha256
        return "192.168.31.10"

    def fake_client_factory(
        callback_api_version: mqtt.CallbackAPIVersion,
        client_id: str,
        reconnect_on_failure: bool,
    ) -> FakePahoConnectClient:
        _ = callback_api_version
        _ = client_id
        _ = reconnect_on_failure
        return fake_client

    monkeypatch.setattr(bambu, "validate_self_signed_bambu_target", fake_validation)
    monkeypatch.setattr(mqtt, "Client", fake_client_factory)
    access_code = "DUMMY_ACCESS_CODE"
    client = BambuBedClient(BambuSettings("printer.local", "ABC123", access_code), Console(file=StringIO()))

    with pytest.raises(BambuMqttError, match="stop after connect host capture"):
        client.connect()

    assert fake_client.username == "bblp"
    assert fake_client.password == client.settings.access_code
    assert fake_client.connected_host == "192.168.31.10"
    assert fake_client.connected_port == 8883


def test_safe_bed_gcode_when_temp_is_in_range() -> None:
    assert safe_bed_gcode(45) == "M140 S45"


def test_safe_bed_gcode_when_temp_exceeds_limit() -> None:
    with pytest.raises(BambuMqttError, match="outside safe range"):
        safe_bed_gcode(121)


def test_record_report_when_raw_report_enabled_still_updates_latest_print() -> None:
    client = BambuBedClient(BambuSettings("printer.local", "ABC123", "code", raw_report=True), Console(file=StringIO()))

    client.record_report(json.dumps({"print": {"bed_temper": "42.0"}}).encode())

    assert client.latest_print == {"bed_temper": "42.0"}


def test_turn_off_heat_when_nozzle_off_fails_still_attempts_bed_off() -> None:
    client = FailingHeatOffClient()

    with pytest.raises(BambuMqttError, match="nozzle off failed"):
        client.turn_off_heat()

    assert any("M104 S0" in payload for payload in client.published)
    assert any("M140 S0" in payload for payload in client.published)


def test_publish_when_qos_1_wait_succeeds() -> None:
    client = BambuBedClient(
        BambuSettings("printer.local", "ABC123", "code", qos=1),
        Console(file=StringIO()),
        FakeMqttClient(FakePublishInfo(rc=0, published=True)),
    )

    client.publish(gcode_payload("M140 S41", sequence_id="seq-1"))


def test_publish_when_qos_1_wait_does_not_publish() -> None:
    client = BambuBedClient(
        BambuSettings("printer.local", "ABC123", "code", qos=1),
        Console(file=StringIO()),
        FakeMqttClient(FakePublishInfo(rc=0, published=False)),
    )

    with pytest.raises(BambuMqttError, match="timed out"):
        client.publish(gcode_payload("M140 S41", sequence_id="seq-1"))
