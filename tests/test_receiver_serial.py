from __future__ import annotations

import pytest

from slimenrf_bed_cal.receiver_serial import (
    TCAL_AUTO_OFF_COMMAND,
    ReceiverSerialError,
    ensure_receiver_command_accepted,
)


def test_ensure_receiver_command_accepted_when_tcal_auto_off_ack_seen() -> None:
    ensure_receiver_command_accepted(
        ["T-Cal auto-calibration disable request sent to all active trackers"],
        TCAL_AUTO_OFF_COMMAND,
    )


def test_ensure_receiver_command_accepted_when_receiver_rejects_command() -> None:
    with pytest.raises(ReceiverSerialError, match="rejected"):
        ensure_receiver_command_accepted(["Unknown command"], TCAL_AUTO_OFF_COMMAND)


def test_ensure_receiver_command_accepted_when_ack_is_missing() -> None:
    with pytest.raises(ReceiverSerialError, match="not acknowledged"):
        ensure_receiver_command_accepted([], TCAL_AUTO_OFF_COMMAND)
