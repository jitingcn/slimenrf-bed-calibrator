from __future__ import annotations

from slimenrf_bed_cal.final_stage import FinalStageConfig, final_stage_ready, parse_report_temp


def test_parse_report_temp_when_value_is_numeric_text() -> None:
    assert parse_report_temp("42.5") == 42.5


def test_parse_report_temp_when_value_is_bool() -> None:
    assert parse_report_temp(True) is None


def test_final_stage_ready_when_bed_and_trackers_are_ready() -> None:
    config = FinalStageConfig(
        enabled=True,
        bed_temp=45,
        bed_tolerance_c=0.5,
        tracker_min_c=42.0,
        hold_seconds=180,
        status_poll_seconds=2.0,
    )

    assert final_stage_ready(44.6, [], [], config)
