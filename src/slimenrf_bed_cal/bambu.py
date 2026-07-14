from __future__ import annotations

import json
import ssl
import time
from dataclasses import dataclass
from threading import Event
from typing import Final, Protocol, override

import paho.mqtt.client as mqtt
from rich.console import Console

from slimenrf_bed_cal.bambu_masking import mask_serial
from slimenrf_bed_cal.bambu_security import BambuTargetError, validate_self_signed_bambu_target
from slimenrf_bed_cal.json_types import JsonObject, parse_json_object

DEFAULT_PORT: Final = 8883
MIN_BED_TEMP_C: Final = 0
MAX_BED_TEMP_C: Final = 120
REPORT_KEYS: Final = (
    "command",
    "gcode_state",
    "bed_temper",
    "bed_target_temper",
    "nozzle_temper",
    "nozzle_target_temper",
    "mc_percent",
    "mc_remaining_time",
)


@dataclass(frozen=True, slots=True)
class BambuSettings:
    host: str
    serial: str
    access_code: str
    port: int = DEFAULT_PORT
    qos: int = 0
    dry_run: bool = False
    raw_report: bool = False
    insecure_tls: bool = True
    tls_fingerprint: str | None = None


@dataclass(frozen=True, slots=True)
class BambuMqttError(Exception):
    action: str
    reason: str

    @override
    def __str__(self) -> str:
        return f"{self.action} failed: {self.reason}"


class PublishResult(Protocol):
    @property
    def rc(self) -> int: ...

    def wait_for_publish(self, timeout: int) -> None: ...

    def is_published(self) -> bool: ...


class MqttPublisher(Protocol):
    def publish(self, topic: str, payload: str, qos: int) -> PublishResult: ...


@dataclass(frozen=True, slots=True)
class PahoPublishResult:
    info: mqtt.MQTTMessageInfo

    @property
    def rc(self) -> int:
        return self.info.rc

    def wait_for_publish(self, timeout: int) -> None:
        self.info.wait_for_publish(timeout=timeout)

    def is_published(self) -> bool:
        return self.info.is_published()


@dataclass(frozen=True, slots=True)
class PahoPublisher:
    client: mqtt.Client

    def publish(self, topic: str, payload: str, qos: int) -> PublishResult:
        return PahoPublishResult(self.client.publish(topic, payload, qos=qos))


def now_text() -> str:
    return time.strftime("%H:%M:%S")


def request_topic(settings: BambuSettings) -> str:
    return f"device/{settings.serial}/request"


def report_topic(settings: BambuSettings) -> str:
    return f"device/{settings.serial}/report"


def display_request_topic(settings: BambuSettings) -> str:
    return f"device/{mask_serial(settings.serial)}/request"


def display_report_topic(settings: BambuSettings) -> str:
    return f"device/{mask_serial(settings.serial)}/report"


def gcode_payload(line: str, sequence_id: str | None = None) -> JsonObject:
    return {
        "print": {
            "command": "gcode_line",
            "param": line,
            "sequence_id": sequence_id or str(time.time_ns()),
        }
    }


def pushall_payload(sequence_id: str | None = None) -> JsonObject:
    return {"pushing": {"sequence_id": sequence_id or str(time.time_ns()), "command": "pushall"}}


def safe_bed_gcode(temp_c: int) -> str:
    if temp_c < MIN_BED_TEMP_C or temp_c > MAX_BED_TEMP_C:
        raise BambuMqttError("set bed", f"temperature {temp_c}C is outside safe range 0..120C")
    return f"M140 S{temp_c}"


def report_summary(raw: bytes) -> JsonObject:
    text = raw.decode("utf-8", errors="replace")
    parsed = parse_json_object(text)
    match parsed:  # noqa: RUF100  # noqa: MATCH_OK
        case {"print": dict() as print_data}:
            summary: JsonObject = {}
            for key in REPORT_KEYS:
                value = print_data.get(key)
                if value is not None:
                    summary[key] = value
            return summary or {"raw": text[:800]}
        case None:
            return {"raw": text[:800]}
        case _:
            return {"raw": text[:800]}


class BambuBedClient:
    def __init__(self, settings: BambuSettings, console: Console, publisher: MqttPublisher | None = None) -> None:
        self.settings: BambuSettings = settings
        self.console: Console = console
        self.latest_print: JsonObject = {}
        self._client: mqtt.Client | None = None
        self._publisher: MqttPublisher | None = publisher

    def connect(self) -> None:
        if self.settings.dry_run:
            self.console.print(f"[dim]{now_text()}[/dim] [blue]DRY CONNECT[/blue] {self.settings.host}")
            return
        connect_host = self.settings.host
        if self.settings.insecure_tls:
            try:
                connect_host = validate_self_signed_bambu_target(
                    self.settings.host,
                    self.settings.port,
                    self.settings.serial,
                    fingerprint_sha256=self.settings.tls_fingerprint,
                )
            except BambuTargetError as exc:
                raise BambuMqttError("connect", str(exc)) from exc
        connected = Event()
        failures: list[str] = []
        client = mqtt.Client(
            callback_api_version=mqtt.CallbackAPIVersion.VERSION2,
            client_id=f"slimenrf-bed-cal-{int(time.time())}",
            reconnect_on_failure=False,
        )
        client.username_pw_set("bblp", self.settings.access_code)
        if self.settings.insecure_tls:
            client.tls_set(cert_reqs=ssl.CERT_NONE)
            client.tls_insecure_set(True)
        else:
            client.tls_set()

        def on_connect(
            conn: mqtt.Client,
            _userdata: None,
            _flags: mqtt.ConnectFlags,
            reason_code: mqtt.ReasonCode,
            _properties: mqtt.Properties | None,
        ) -> None:
            self.console.print(f"[dim]{now_text()}[/dim] [blue]CONNACK[/blue] {reason_code}")
            if reason_code.is_failure:
                failures.append(str(reason_code))
            else:
                _ = conn.subscribe(report_topic(self.settings), qos=0)
                self.console.print(f"[dim]{now_text()}[/dim] [blue]SUB[/blue] {display_report_topic(self.settings)}")
            connected.set()

        def on_message(_conn: mqtt.Client, _userdata: None, message: mqtt.MQTTMessage) -> None:
            self.record_report(message.payload)

        def on_disconnect(
            _conn: mqtt.Client,
            _userdata: None,
            _flags: mqtt.DisconnectFlags,
            reason_code: mqtt.ReasonCode,
            _properties: mqtt.Properties | None,
        ) -> None:
            self.console.print(f"[dim]{now_text()}[/dim] [blue]DISCONNECT[/blue] {reason_code}")

        client.on_connect = on_connect
        client.on_message = on_message
        client.on_disconnect = on_disconnect
        self.console.print(f"[dim]{now_text()}[/dim] [blue]CONNECT[/blue] {connect_host}:{self.settings.port}")
        self._client = client
        self._publisher = PahoPublisher(client)
        try:
            _ = client.connect(connect_host, self.settings.port, keepalive=30)
            _ = client.loop_start()
        except OSError as exc:
            self.close()
            raise BambuMqttError("connect", str(exc)) from exc
        if not connected.wait(15):
            self.close()
            raise BambuMqttError("connect", "timed out waiting for CONNACK")
        if failures:
            self.close()
            raise BambuMqttError("connect", failures[0])

    def close(self) -> None:
        if self._client is None:
            return
        _ = self._client.disconnect()
        _ = self._client.loop_stop()
        self._client = None
        self._publisher = None

    def publish(self, payload: JsonObject) -> None:
        text = json.dumps(payload, separators=(",", ":"))
        self.console.print(f"[dim]{now_text()}[/dim] [green]PUB[/green] {display_request_topic(self.settings)} {text}")
        if self.settings.dry_run:
            return
        if self._publisher is None:
            raise BambuMqttError("publish", "client is not connected")
        info = self._publisher.publish(request_topic(self.settings), text, qos=self.settings.qos)
        if info.rc != mqtt.MQTT_ERR_SUCCESS:
            raise BambuMqttError("publish", mqtt.error_string(info.rc))
        if self.settings.qos == 1:
            info.wait_for_publish(timeout=10)
            if not info.is_published():
                raise BambuMqttError("publish", "timed out waiting for PUBACK")

    def request_status(self, wait_seconds: float = 5.0) -> None:
        self.publish(pushall_payload())
        if not self.settings.dry_run:
            time.sleep(wait_seconds)

    def set_bed(self, temp_c: int) -> None:
        self.publish(gcode_payload(safe_bed_gcode(temp_c)))

    def set_nozzle(self, temp_c: int) -> None:
        self.publish(gcode_payload(f"M104 S{temp_c}"))

    def turn_off_heat(self) -> None:
        failures: list[str] = []
        for command in ("M104 S0", safe_bed_gcode(0)):
            try:
                self.publish(gcode_payload(command))
            except BambuMqttError as exc:
                failures.append(str(exc))
        if failures:
            raise BambuMqttError("turn off heat", "; ".join(failures))

    def record_report(self, raw: bytes) -> None:
        print_data = parse_json_object(raw)
        match print_data:  # noqa: RUF100  # noqa: MATCH_OK
            case {"print": dict() as latest_print}:
                self.latest_print = latest_print
            case _:
                pass
        if self.settings.raw_report:
            self.console.print(f"[dim]{now_text()}[/dim] [cyan]REPORT[/cyan] {raw.decode('utf-8', errors='replace')}")
            return
        summary = report_summary(raw)
        self.console.print(f"[dim]{now_text()}[/dim] [cyan]REPORT[/cyan] {json.dumps(summary, ensure_ascii=False)}")
