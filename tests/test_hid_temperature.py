from __future__ import annotations

from slimenrf_bed_cal.hid_temperature import (
    HidDeviceInfo,
    decode_normal_temp,
    hid_device_log_text,
    parse_normal_report,
)


def test_decode_normal_temp_when_raw_value_is_zero() -> None:
    assert decode_normal_temp(0) is None


def test_hid_device_log_text_masks_receiver_serial() -> None:
    serial = "RECEIVERSECRET123"
    info = HidDeviceInfo(
        path=f"dummy-path-{serial}".encode(),
        interface_number=0,
        usage_page=1,
        usage=2,
        product="Dummy Receiver",
        serial=serial,
    )

    text = hid_device_log_text(info, 0)

    assert serial not in text
    assert "RECE...T123" in text


def test_parse_normal_report_when_report_contains_two_tracker_chunks() -> None:
    report = bytearray(64)
    report[0] = 0
    report[1] = 7
    report[4] = 160
    report[15] = 202
    report[16] = 2
    report[17] = 8
    report[20] = 164
    report[31] = 199

    samples = parse_normal_report(bytes(report), received_at=123.0)

    assert [(sample.tracker_id, sample.temp_c, sample.packet_type, sample.rssi) for sample in samples] == [
        (7, 41.0, 0, 202),
        (8, 43.0, 2, 199),
    ]
