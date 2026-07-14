from __future__ import annotations

from dataclasses import replace
from pathlib import Path

import typer

from slimenrf_bed_cal.app_config import ConfigFileError, ConfigSelectionError
from slimenrf_bed_cal.bambu import BambuMqttError
from slimenrf_bed_cal.bambu_discovery import BambuDiscoveryError
from slimenrf_bed_cal.config import RunConfig, build_run_config, default_cli_config_input
from slimenrf_bed_cal.csv_log import CsvLogError
from slimenrf_bed_cal.gui_models import RunAction, StartRunRequest
from slimenrf_bed_cal.hid_temperature import HidOpenError
from slimenrf_bed_cal.receiver_serial import ReceiverSerialError


def build_gui_run_config(request: StartRunRequest) -> RunConfig:
    form = request.calibration
    defaults = default_cli_config_input()
    discover_seconds = min(form.discover_seconds, 0.5) if request.dry_run else form.discover_seconds
    hold_seconds = min(form.hold_seconds, 2) if request.dry_run else form.hold_seconds
    final_hold_seconds = min(form.final_hold_seconds, 3) if request.dry_run else form.final_hold_seconds
    raw = replace(
        defaults,
        start_temp=form.start_temp,
        end_temp=form.end_temp,
        discover_seconds=discover_seconds,
        tracker_ids=form.tracker_ids,
        tolerance_c=form.tolerance_c,
        hold_seconds=hold_seconds,
        csv_path=None if request.dry_run else (Path(form.csv_path) if form.csv_path else None),
        final_tcal_auto_off=form.final_tcal_auto_off,
        final_bed_temp=form.end_temp,
        final_tracker_min_c=form.final_tracker_min_c,
        final_hold_seconds=final_hold_seconds,
        receiver_serial_port=form.receiver_serial_port,
        adaptive_bed=form.adaptive_bed,
        dry_run=request.dry_run,
        turn_off=True,
    )
    return build_run_config(raw)


def starting_message(action: RunAction) -> str:
    match action:  # noqa: RUF100  # noqa: MATCH_OK
        case RunAction.PRINTER_STATUS:
            return "正在检测打印机"
        case RunAction.READ_TEMP:
            return "正在读取追踪器温度"
        case RunAction.CALIBRATE:
            return "正在准备校准"


def success_message(action: RunAction) -> str:
    match action:  # noqa: RUF100  # noqa: MATCH_OK
        case RunAction.PRINTER_STATUS:
            return "打印机连接正常"
        case RunAction.READ_TEMP:
            return "追踪器温度读取完成"
        case RunAction.CALIBRATE:
            return "校准完成, 热床已关闭"


def user_error_message(error: Exception) -> str:
    match error:  # noqa: RUF100  # noqa: MATCH_OK
        case HidOpenError():
            message = "未找到 SlimeNRF 接收器。请连接接收器并检查 HID\u00a0权\u2060限。"
        case BambuDiscoveryError():
            message = "未找到打印机。请确认打印机处于 LAN 模式, 或填写 IP 地址。"
        case BambuMqttError():
            message = f"打印机连接失败: {error}"
        case ConfigFileError() | ConfigSelectionError():
            message = f"打印机配置错误: {error}"
        case CsvLogError():
            message = f"无法写入 CSV: {error}"
        case ReceiverSerialError():
            message = f"接收器串口操作失败: {error}"
        case typer.BadParameter():
            message = f"校准参数错误: {error}"
        case _:
            message = str(error) or type(error).__name__
    return message
