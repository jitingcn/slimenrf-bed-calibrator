from __future__ import annotations

import time
from collections.abc import Mapping
from dataclasses import dataclass
from typing import Final, Protocol, override

from rich.console import Console

from slimenrf_bed_cal.bambu_masking import mask_serial

SLIME_VID: Final = 0x1209
SLIME_PID: Final = 0x7690
REPORT_SIZE: Final = 64
NORMAL_PACKET_SIZE: Final = 16

type HidField = bytes | str | int | None
type HidRawDevice = Mapping[str, HidField]


class HidHandle(Protocol):
    def open_path(self, path: bytes) -> None: ...

    def read(self, length: int, timeout_ms: int = 0) -> list[int]: ...

    def close(self) -> None: ...


class TemperatureReader(Protocol):
    def read_samples(self, timeout_ms: int) -> list[TempSample]: ...


@dataclass(frozen=True, slots=True)
class HidDeviceInfo:
    path: bytes
    interface_number: int | None
    usage_page: int | None
    usage: int | None
    product: str
    serial: str


@dataclass(frozen=True, slots=True)
class HidSelector:
    device_index: int | None
    serial: str | None
    path: str | None


@dataclass(frozen=True, slots=True)
class TempSample:
    tracker_id: int
    temp_c: float
    packet_type: int
    rssi: int
    raw_temp: int
    received_at: float


@dataclass(frozen=True, slots=True)
class HidOpenError(Exception):
    reason: str

    @override
    def __str__(self) -> str:
        return f"SlimeNRF HID open failed: {self.reason}"


def decode_normal_temp(raw_temp: int) -> float | None:
    if raw_temp == 0:
        return None
    return (float(raw_temp) - 128.0) / 2.0 + 25.0


def path_text(info: HidDeviceInfo) -> str:
    return info.path.decode(errors="replace")


def hid_device_log_text(info: HidDeviceInfo, index: int) -> str:
    return (
        f"[blue]HID[/blue] [{index}] iface={info.interface_number} "
        f"path={_masked_path_text(info)!r} product={info.product!r} serial={mask_serial(info.serial)!r}"
    )


def enumerate_slime_hid() -> list[HidDeviceInfo]:
    import hid

    raw_devices: list[HidRawDevice] = hid.enumerate(SLIME_VID, SLIME_PID)
    return [_device_info(raw) for raw in raw_devices]


def select_slime_hid(devices: list[HidDeviceInfo], selector: HidSelector) -> HidDeviceInfo:
    if selector.device_index is not None:
        if selector.device_index < 0 or selector.device_index >= len(devices):
            raise HidOpenError(f"device index {selector.device_index} is out of range 0..{len(devices) - 1}")
        return devices[selector.device_index]
    if selector.serial:
        return _select_by_field(devices, selector.serial, "serial")
    if selector.path:
        return _select_by_field(devices, selector.path, "path")
    if len(devices) == 1:
        return devices[0]
    raise HidOpenError("multiple receivers found; pass --hid-device, --hid-serial, or --hid-path")


def parse_normal_report(report: bytes, received_at: float) -> list[TempSample]:
    samples: list[TempSample] = []
    for offset in range(0, len(report), NORMAL_PACKET_SIZE):
        chunk = report[offset : offset + NORMAL_PACKET_SIZE]
        if len(chunk) != NORMAL_PACKET_SIZE or all(byte == 0 for byte in chunk):
            continue
        packet_type = chunk[0]
        if packet_type not in (0, 2):
            continue
        temp = decode_normal_temp(chunk[4])
        if temp is None:
            continue
        samples.append(
            TempSample(
                tracker_id=chunk[1],
                temp_c=temp,
                packet_type=packet_type,
                rssi=chunk[15],
                raw_temp=chunk[4],
                received_at=received_at,
            )
        )
    return samples


class SlimeHidTempReader:
    def __init__(self, info: HidDeviceInfo, handle: HidHandle, console: Console) -> None:
        self.info: HidDeviceInfo = info
        self._handle: HidHandle = handle
        self.console: Console = console

    @classmethod
    def open(cls, selector: HidSelector, console: Console) -> SlimeHidTempReader:
        import hid

        devices = enumerate_slime_hid()
        if not devices:
            raise HidOpenError("no USB HID device with VID:PID 1209:7690 was found")
        for idx, info in enumerate(devices):
            console.print(hid_device_log_text(info, idx))
        device = select_slime_hid(devices, selector)
        handle: HidHandle = hid.device()
        try:
            handle.open_path(device.path)
        except OSError as exc:
            raise HidOpenError("permission denied or busy; run with sudo or add a udev rule") from exc
        console.print(
            f"[green]HID opened[/green] path={_masked_path_text(device)!r} serial={mask_serial(device.serial)!r}"
        )
        return cls(device, handle, console)

    def read_samples(self, timeout_ms: int) -> list[TempSample]:
        data = self._handle.read(REPORT_SIZE, timeout_ms=timeout_ms)
        if not data:
            return []
        return parse_normal_report(bytes(data), time.monotonic())

    def close(self) -> None:
        self._handle.close()


def _int_field(raw: HidRawDevice, key: str) -> int | None:
    value = raw.get(key)
    return value if isinstance(value, int) else None


def _str_field(raw: HidRawDevice, key: str) -> str:
    value = raw.get(key)
    return value if isinstance(value, str) else ""


def _path_field(raw: HidRawDevice) -> bytes:
    value = raw.get("path")
    if isinstance(value, bytes):
        return value
    if isinstance(value, str):
        return value.encode()
    return b""


def _device_info(raw: HidRawDevice) -> HidDeviceInfo:
    return HidDeviceInfo(
        path=_path_field(raw),
        interface_number=_int_field(raw, "interface_number"),
        usage_page=_int_field(raw, "usage_page"),
        usage=_int_field(raw, "usage"),
        product=_str_field(raw, "product_string"),
        serial=_str_field(raw, "serial_number"),
    )


def _masked_path_text(info: HidDeviceInfo) -> str:
    path = path_text(info)
    return path.replace(info.serial, mask_serial(info.serial)) if info.serial else path


def _select_by_field(devices: list[HidDeviceInfo], selector_value: str, field_name: str) -> HidDeviceInfo:
    match field_name:  # noqa: RUF100  # noqa: MATCH_OK
        case "serial":
            matches = [device for device in devices if device.serial == selector_value]
        case "path":
            matches = [device for device in devices if path_text(device) == selector_value]
        case _:
            raise HidOpenError(f"unsupported HID selector field {field_name!r}")
    if len(matches) == 1:
        return matches[0]
    if matches:
        raise HidOpenError(f"{field_name} selector matched {len(matches)} devices")
    raise HidOpenError(f"no receiver matched {field_name}={selector_value!r}")
