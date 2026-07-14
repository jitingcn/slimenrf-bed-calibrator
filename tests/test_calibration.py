from __future__ import annotations

from slimenrf_bed_cal.calibration import (
    AdaptiveBedConfig,
    AdaptiveBedState,
    ReadinessCheck,
    next_adaptive_bed_target,
    ready_trackers,
)
from slimenrf_bed_cal.hid_temperature import TempSample


def sample(tracker_id: int, temp_c: float, received_at: float) -> TempSample:
    return TempSample(
        tracker_id=tracker_id,
        temp_c=temp_c,
        packet_type=0,
        rssi=200,
        raw_temp=160,
        received_at=received_at,
    )


def test_ready_trackers_when_tracker_is_missing_or_cold() -> None:
    temps = {
        1: sample(1, 40.0, received_at=95.0),
        2: sample(2, 38.5, received_at=100.0),
    }

    missing, cold = ready_trackers(
        ReadinessCheck(
            target_c=40.0,
            selected=frozenset({1, 2, 3}),
            tolerance_c=0.5,
            stale_seconds=3.0,
        ),
        temps,
        now=100.0,
    )

    assert missing == [1, 3]
    assert cold == [(2, 38.5)]


def test_next_adaptive_bed_target_when_tracker_rise_is_slow() -> None:
    config = AdaptiveBedConfig(
        enabled=True,
        max_lead_c=3,
        step_c=1,
        step_seconds=60.0,
        rate_window_seconds=60.0,
        max_rise_c_per_second=0.01,
    )

    assert (
        next_adaptive_bed_target(
            AdaptiveBedState(
                target_c=40,
                current_bed_target_c=40,
                tracker_rise_c_per_second=0.005,
                seconds_since_step=61.0,
                target_ready=False,
                bed_cap_c=45,
            ),
            config,
        )
        == 41
    )
