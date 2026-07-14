from __future__ import annotations

from enum import StrEnum
from typing import ClassVar

from pydantic import BaseModel, ConfigDict, Field, SecretStr, model_validator
from pydantic_core import PydanticCustomError

from slimenrf_bed_cal.bambu import DEFAULT_PORT, MAX_BED_TEMP_C, MIN_BED_TEMP_C
from slimenrf_bed_cal.config import (
    DEFAULT_DISCOVER_SECONDS,
    DEFAULT_END_TEMP,
    DEFAULT_FINAL_HOLD_SECONDS,
    DEFAULT_FINAL_TRACKER_MIN_C,
    DEFAULT_HOLD_SECONDS,
    DEFAULT_RECEIVER_SERIAL_PORT,
    DEFAULT_START_TEMP,
    DEFAULT_TOLERANCE_C,
)


class RunAction(StrEnum):
    PRINTER_STATUS = "printer-status"
    READ_TEMP = "read-temp"
    CALIBRATE = "calibrate"


class RunStatus(StrEnum):
    IDLE = "idle"
    RUNNING = "running"
    STOPPING = "stopping"
    SUCCEEDED = "succeeded"
    FAILED = "failed"
    CANCELLED = "cancelled"


class GuiModel(BaseModel):
    model_config: ClassVar[ConfigDict] = ConfigDict(frozen=True, extra="forbid", str_strip_whitespace=True)


class PrinterView(GuiModel):
    selector: str
    id: str | None
    name: str | None
    host: str | None
    port: int
    has_access_code: bool
    verify_tls: bool
    tls_fingerprint: str | None


class CalibrationForm(GuiModel):
    start_temp: int = Field(default=DEFAULT_START_TEMP, ge=MIN_BED_TEMP_C, le=MAX_BED_TEMP_C)
    end_temp: int = Field(default=DEFAULT_END_TEMP, ge=MIN_BED_TEMP_C, le=MAX_BED_TEMP_C)
    hold_seconds: int = Field(default=DEFAULT_HOLD_SECONDS, ge=0, le=3600)
    tolerance_c: float = Field(default=DEFAULT_TOLERANCE_C, ge=0.0, le=10.0)
    tracker_ids: str = "all"
    csv_path: str = "temp_cal.csv"
    discover_seconds: float = Field(default=DEFAULT_DISCOVER_SECONDS, ge=0.5, le=60.0)
    final_tcal_auto_off: bool = True
    final_tracker_min_c: float = Field(default=DEFAULT_FINAL_TRACKER_MIN_C, ge=0.0, le=MAX_BED_TEMP_C)
    final_hold_seconds: int = Field(default=DEFAULT_FINAL_HOLD_SECONDS, ge=0, le=3600)
    receiver_serial_port: str = DEFAULT_RECEIVER_SERIAL_PORT
    adaptive_bed: bool = True

    @model_validator(mode="after")
    def validate_temperature_range(self) -> CalibrationForm:
        if self.start_temp > self.end_temp:
            raise PydanticCustomError("temperature_range", "结束温度不能低于起始温度")
        return self


class PrinterSaveRequest(GuiModel):
    existing_selector: str | None = None
    id: str | None = None
    name: str | None = None
    host: str | None = None
    access_code: SecretStr | None = None
    port: int = Field(default=DEFAULT_PORT, ge=1, le=65535)
    verify_tls: bool = False
    tls_fingerprint: str | None = None

    @model_validator(mode="after")
    def require_name_or_id(self) -> PrinterSaveRequest:
        if not self.id and not self.name:
            raise PydanticCustomError("printer_selector", "打印机名称或 ID 至少填写一个")
        return self


class PrinterDeleteRequest(GuiModel):
    selector: str = Field(min_length=1)


class StartRunRequest(GuiModel):
    action: RunAction
    printer_selector: str | None = None
    read_seconds: float = Field(default=10.0, ge=1.0, le=300.0)
    dry_run: bool = False
    calibration: CalibrationForm = Field(default_factory=CalibrationForm)

    @model_validator(mode="after")
    def require_printer_for_printer_actions(self) -> StartRunRequest:
        if self.action is not RunAction.READ_TEMP and not self.printer_selector:
            raise PydanticCustomError("printer_required", "请先选择打印机")
        return self


class RunSnapshot(GuiModel):
    status: RunStatus
    action: RunAction | None
    message: str
    started_at: float | None
    finished_at: float | None
    elapsed_seconds: float
    current_target_c: int | None
    end_target_c: int | None
    logs: tuple[str, ...]


class BootstrapResponse(GuiModel):
    config_path: str
    printers: tuple[PrinterView, ...]
    defaults: CalibrationForm
    run: RunSnapshot
