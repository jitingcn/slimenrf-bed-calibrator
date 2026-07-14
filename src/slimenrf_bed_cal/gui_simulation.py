from __future__ import annotations

import time
from typing import final

from slimenrf_bed_cal.hid_temperature import TempSample


@final
class SimulatedTemperatureReader:
    def __init__(self, temp_c: float) -> None:
        self._temp_c = temp_c

    def read_samples(self, timeout_ms: int = 500) -> list[TempSample]:
        time.sleep(max(0.0, min(timeout_ms / 1000.0, 0.5)))
        return [
            TempSample(
                tracker_id=1,
                temp_c=self._temp_c,
                packet_type=0,
                rssi=200,
                raw_temp=int(self._temp_c * 16),
                received_at=time.monotonic(),
            )
        ]

    def close(self) -> None:
        return
