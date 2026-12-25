import { locale, signal, Storage } from "nsh";
import { setLocale } from "nsh/i18n";

export type AppLocale = "zh-Hans" | "en";

const STORAGE_KEY = "bedcal.locale";

const zhHans = {
  "app.title": "SlimeNRF 热床温漂校准台",
  "app.experimental": "实验性工具：请全程有人值守，校准精度与稳定性尚未在全部机型上完全验证。",
  "app.devices": "设备连接",
  "app.gallery": "组件画廊",
  "app.backToWorkbench": "返回工作台",
  "app.theme.system": "外观：跟随系统",
  "app.theme.light": "外观：浅色",
  "app.theme.dark": "外观：深色",
  "app.lang.switch": "EN",
  "app.lang.label": "切换语言",

  "status.idle": "空闲",
  "status.running": "运行中",
  "status.stopping": "正在停止",
  "status.succeeded": "已完成",
  "status.failed": "出错",
  "status.cancelled": "已停止",
  "status.ready": "就绪：选择打印机或开启模拟模式即可开始。",

  "phase.idle": "待机",
  "phase.discovering": "检测追踪器",
  "phase.connecting": "连接打印机",
  "phase.ramping": "恒速升温",
  "phase.holding": "阶段保持",
  "phase.pausedStale": "信号暂断（暂停计时）",
  "phase.finalHold": "终温保持",
  "phase.sendingTcalOff": "关闭 T-Cal 自动校准",
  "phase.coolingDown": "关闭加热并冷却",
  "phase.completed": "已完成",
  "phase.stopped": "已安全停止",
  "phase.failed": "运行失败",

  "backend.startPrinter": "正在连接 Bambu 打印机并读取热床状态…",
  "backend.startTrackers": "正在读取 SlimeNRF 接收器追踪器温度…",
  "backend.startCalibration": "正在启动热床闭环升温校准…",
  "backend.startSetBed": "正在设置热床温度（喷嘴强制 0 °C）…",
  "backend.startRamp": "正在执行热床开环阶梯升温…",
  "backend.startTcalOff": "正在通过接收器串口发送 T-Cal 自动关闭指令…",
  "backend.stopping": "正在停止并发送关闭热床/喷嘴指令…",
  "backend.connectingPrinter": "追踪器已就绪，正在连接打印机…",
  "backend.ramping": "正在以目标速率闭环升温（环境温差自动补偿中）…",
  "backend.holding": "已到达阶段目标温度，正在累计精确保持时长…",
  "backend.finalHold": "已到达终温，正在累计最终 T-Cal 保持时长…",
  "backend.holdPaused": "追踪器信号暂断或温度波动，保持计时已暂停（等待恢复）…",
  "backend.sendingTcalOff": "终温保持完成，正在发送 T-Cal 关闭指令…",
  "backend.printerOk": "打印机连接正常，已获取热床状态。",
  "backend.trackersDone": "已读取追踪器温度。",
  "backend.calibrationDone": "校准流程已完成。",
  "backend.tcalOffDone": "已收到接收器 T-Cal 关闭确认。",
  "backend.cancelled": "已停止任务并完成关火清理。",
  "backend.error": "运行中断，请查看下方错误详情与日志。",

  "rail.printerSection": "Bambu 打印机",
  "rail.printerPlaceholder": "选择已配置打印机…",
  "rail.noPrinters": "尚未配置打印机，点击下方“管理 / 扫描”添加。",
  "rail.managePrinters": "管理 / 扫描…",
  "rail.lanAuto": "局域网自动",
  "rail.lanKey": "已存访问码",
  "rail.noKey": "缺少访问码",
  "rail.slimeTag": "SlimeNRF",
  "rail.receiverSection": "SlimeNRF 接收器",
  "rail.hidFound": "已发现 %{count} 个 HID 接收器",
  "rail.hidNone": "未检测到 HID 接收器（1209:7690）",
  "rail.serialPort": "接收器串口（用于关闭 T-Cal）",
  "rail.serialAuto": "自动检测 SlimeNRF 串口",
  "rail.refreshDevices": "刷新设备",
  "rail.diagnostics": "设备自检",
  "rail.testPrinter": "测试打印机",
  "rail.checkTrackers": "检测追踪器",
  "rail.configPath": "配置文件",

  "hero.start": "开始校准",
  "hero.stop": "紧急停止并关热床",
  "hero.simulation": "模拟模式",
  "hero.simulationBanner": "当前为模拟模式：使用本地热力学模型 40× 加速演示，不会向真实打印机发热量。",
  "hero.simAmbient": "模拟室温",
  "hero.trackerAvg": "追踪器均温",
  "hero.trackerRange": "范围 %{min}–%{max} °C",
  "hero.rate": "实测 / 目标速率",
  "hero.ambientOffset": "环境补偿 %{offset} °C",
  "hero.bed": "热床实测 / 设定",
  "hero.hold": "恒温保持计时",
  "hero.holdPaused": "已暂停：%{reason}",
  "hero.eta": "预计剩余",
  "hero.step": "阶段 %{current}/%{total}",
  "hero.safetyConfirmed": "安全确认：已发送 M104 S0 / M140 S0 并确认热床加热已关闭。",
  "hero.safetyUnconfirmed": "注意：未能收到热床目标归零回执，请在打印机屏幕确认热床已关闭！",
  "hero.tcalFailed": "接收器串口未能自动关闭 T-Cal，请检查 USB 串口后重试：",
  "hero.retryTcalOff": "重发 T-Cal 关闭指令",

  "tabs.monitor": "实时曲线",
  "tabs.trackers": "追踪器 (%{count})",
  "tabs.profile": "校准参数",

  "chart.title": "实时热力学曲线",
  "chart.subtitle": "追踪器均温与极差带、参考目标曲线、热床实测与设定温度",
  "chart.emptyTitle": "等待采集温度曲线",
  "chart.emptyDesc": "点击“开始校准”或开启“模拟模式”查看闭环升温与保持曲线。",
  "chart.legend.tracker": "追踪器均温（阴影=极差）",
  "chart.legend.target": "目标轨迹",
  "chart.legend.bedActual": "热床实测",
  "chart.legend.bedTarget": "热床设定",
  "chart.hover": "时间 %{time} · 追踪器 %{mean} °C（%{min}–%{max}）· 目标 %{target} °C · 热床 %{bed} / %{cmd} °C",

  "trackers.title": "追踪器实时温度",
  "trackers.subtitle": "开始前点击卡片可切换是否纳入控温与保持判定；固件默认忽略 ≥ 45.0 °C 采样。",
  "trackers.emptyTitle": "尚未收到追踪器温度",
  "trackers.emptyDesc": "点击左侧“检测追踪器”或在模拟模式下启动校准以查看每个追踪器状态。",
  "trackers.selectAll": "全选",
  "trackers.rssi": "信号",
  "trackers.stale": "超时",
  "trackers.inBand": "达标",
  "trackers.heating": "升温中",
  "trackers.excluded": "已排除",
  "trackers.cardA11y": "追踪器 #%{id}，%{temp} °C，%{state}",
  "trackers.magWarn": "检测到负温度：磁性热床可能触发了磁力计干扰反号，请先向追踪器发送 `send all mag off`。",

  "profile.mode": "控温模式",
  "profile.mode.smooth": "平滑恒速升温（推荐）",
  "profile.mode.step": "阶梯分段保持",
  "profile.modeDesc.smooth": "以恒定速率（默认 0.5 °C/min，远低于固件 2.4 °C/min 丢弃上限）连续升温至终温，并在终温精确保持。",
  "profile.modeDesc.step": "按设定步长逐级升温，在每个台阶等待全部选中追踪器进入容差带后再累计精确保持时长。",
  "profile.startTemp": "起始温度",
  "profile.endTemp": "目标终温",
  "profile.endTempHelp": "默认 44.5 °C（SlimeNRF 固件默认丢弃 ≥ 45.0 °C 数据）。",
  "profile.targetRate": "目标升温速率",
  "profile.targetRateHelp": "固件允许上限 2.4 °C/min；0.5 °C/min 可使每 0.5 °C 分箱获得稳定采样。",
  "profile.finalHold": "终温保持时长",
  "profile.maxBed": "热床安全上限",
  "profile.stepSize": "每步温升",
  "profile.stepHold": "每步保持时长",
  "profile.csvPath": "CSV 记录文件（可选）",
  "profile.csvPlaceholder": "留空则不保存 CSV",
  "profile.csvAuto": "自动命名",
  "profile.csvBrowse": "选择路径…",
  "profile.advanced": "高级控温与串口设置",
  "profile.advancedSummary": "容差 %{tol} °C · 终温下限 %{min} °C · T-Cal %{tcal}",
  "profile.holdTol": "均温保持容差",
  "profile.finalMin": "终温最低单点",
  "profile.bedTol": "热床跟随容差",
  "profile.discoverSec": "追踪器发现时长",
  "profile.staleSec": "单点掉线判定",
  "profile.staleResetSec": "掉线重置上限",
  "profile.trackerIds": "追踪器 ID 过滤",
  "profile.trackerIdsHelp": "填 all 使用全部在线追踪器，或用逗号分隔编号如 0,1,2。",
  "profile.tcalAutoOff": "终温完成后自动发送 `send all tcal auto off`",
  "profile.tcalCommand": "T-Cal 关闭指令",
  "profile.turnOffHeat": "结束或中止时自动关闭热床与喷嘴（推荐始终开启）",

  "log.title": "运行日志",
  "log.filter.all": "全部",
  "log.filter.events": "关键事件",
  "log.filter.warnings": "警告 / 错误",
  "log.copy": "复制",
  "log.copied": "已复制日志到剪贴板",
  "log.clear": "清空",
  "log.empty": "暂无日志输出。",

  "dialog.printers.title": "管理 Bambu 打印机",
  "dialog.printers.desc": "配置保存到本地 slime-bed-cal.toml；访问码仅用于局域网 MQTT，不会回显。",
  "dialog.printers.scan": "扫描局域网打印机",
  "dialog.printers.scanning": "正在扫描局域网…",
  "dialog.printers.scanEmpty": "未发现局域网 Bambu 打印机，请确认已开启 LAN Only 模式。",
  "dialog.printers.useFound": "填入",
  "dialog.printers.addNew": "新增打印机",
  "dialog.printers.edit": "编辑",
  "dialog.printers.delete": "删除",
  "dialog.printers.id": "标识 ID",
  "dialog.printers.name": "显示名称",
  "dialog.printers.host": "局域网 IP / 主机名",
  "dialog.printers.serial": "序列号（可选，可自动识别）",
  "dialog.printers.serialKeep": "留空则保留已保存的序列号",
  "dialog.printers.accessCode": "LAN 访问码",
  "dialog.printers.accessCodeKeep": "留空则保留已保存的访问码",
  "dialog.printers.hideCode": "隐藏访问码",
  "dialog.printers.showCode": "显示访问码",
  "dialog.printers.port": "MQTT 端口",
  "dialog.printers.tlsSystemCa": "系统 CA 证书",
  "dialog.printers.tlsSelfSigned": "Bambu 局域网自签名",
  "dialog.printers.verifyTls": "启用系统 CA TLS 校验（Bambu 自签名证书请关闭）",
  "dialog.printers.fingerprint": "TLS SHA-256 指纹锁定（可选）",
  "dialog.printers.fingerprintPlaceholder": "SHA-256 十六进制指纹（可选）",
  "dialog.printers.save": "保存配置",
  "dialog.printers.cancel": "取消",
  "dialog.printers.close": "关闭",
  "dialog.printers.saved": "已保存打印机配置",
  "dialog.printers.deleted": "已删除打印机配置",
  "dialog.printers.confirmDeleteTitle": "确认删除打印机？",
  "dialog.printers.confirmDeleteMsg": "将从本地配置文件移除“%{name}”。",

  "close.title": "校准任务正在运行",
  "close.message": "关闭窗口前将停止当前任务并发送 M104 S0 / M140 S0 关闭热床加热。确定现在停止并退出吗？",
  "close.stopAndQuit": "停止并关闭热床",
  "close.keepRunning": "继续运行",

  "common.on": "开启",
  "common.off": "关闭",
} as const;

export type I18nKey = keyof typeof zhHans;

const en: Record<I18nKey, string> = {
  "app.title": "SlimeNRF Bed Calibrator",
  "app.experimental": "Experimental tool: keep hardware attended; calibration accuracy is not yet proven across all setups.",
  "app.devices": "Devices",
  "app.gallery": "UI Gallery",
  "app.backToWorkbench": "Back to Workbench",
  "app.theme.system": "Theme: System",
  "app.theme.light": "Theme: Light",
  "app.theme.dark": "Theme: Dark",
  "app.lang.switch": "中文",
  "app.lang.label": "Switch language",

  "status.idle": "Idle",
  "status.running": "Running",
  "status.stopping": "Stopping",
  "status.succeeded": "Completed",
  "status.failed": "Error",
  "status.cancelled": "Stopped",
  "status.ready": "Ready. Select a printer or enable Simulation to begin.",

  "phase.idle": "Idle",
  "phase.discovering": "Discovering Trackers",
  "phase.connecting": "Connecting Printer",
  "phase.ramping": "Controlled Ramp",
  "phase.holding": "Plateau Hold",
  "phase.pausedStale": "RF Pause (Hold Paused)",
  "phase.finalHold": "Final Soak",
  "phase.sendingTcalOff": "Sending T-Cal Off",
  "phase.coolingDown": "Turning Heat Off",
  "phase.completed": "Completed",
  "phase.stopped": "Stopped Safely",
  "phase.failed": "Failed",

  "backend.startPrinter": "Connecting to Bambu printer and requesting bed status…",
  "backend.startTrackers": "Reading tracker temperatures from SlimeNRF HID receiver…",
  "backend.startCalibration": "Starting closed-loop thermal calibration…",
  "backend.startSetBed": "Setting bed temperature (nozzle forced to 0 °C)…",
  "backend.startRamp": "Running open-loop bed ramp…",
  "backend.startTcalOff": "Sending T-Cal auto-off command over receiver USB serial…",
  "backend.stopping": "Stopping task and sending M104 S0 / M140 S0…",
  "backend.connectingPrinter": "Trackers discovered; connecting to Bambu printer…",
  "backend.ramping": "Closed-loop ramp active with live ambient compensation…",
  "backend.holding": "Holding stage plateau and accumulating verified soak time…",
  "backend.finalHold": "Holding final plateau and accumulating verified T-Cal soak time…",
  "backend.holdPaused": "Hold timer paused while waiting for tracker recovery or band stability…",
  "backend.sendingTcalOff": "Final soak finished; sending T-Cal auto-off command…",
  "backend.printerOk": "Printer connection verified and bed status received.",
  "backend.trackersDone": "Tracker temperature scan finished.",
  "backend.calibrationDone": "Calibration finished.",
  "backend.tcalOffDone": "Receiver acknowledged T-Cal auto-off command.",
  "backend.cancelled": "Stopped and finished heat-off cleanup.",
  "backend.error": "Task failed. Inspect the error detail and run log below.",

  "rail.printerSection": "Bambu Printer",
  "rail.printerPlaceholder": "Select configured printer…",
  "rail.noPrinters": "No printers configured yet. Click Manage / Scan to add one.",
  "rail.managePrinters": "Manage / Scan…",
  "rail.lanAuto": "LAN Auto",
  "rail.lanKey": "LAN Key",
  "rail.noKey": "No Key",
  "rail.slimeTag": "SlimeNRF",
  "rail.receiverSection": "SlimeNRF Receiver",
  "rail.hidFound": "%{count} HID receiver(s) detected",
  "rail.hidNone": "No HID receiver detected (1209:7690)",
  "rail.serialPort": "Receiver Serial Port (for T-Cal Off)",
  "rail.serialAuto": "Auto-detect SlimeNRF serial port",
  "rail.refreshDevices": "Refresh Devices",
  "rail.diagnostics": "Quick Checks",
  "rail.testPrinter": "Test Printer",
  "rail.checkTrackers": "Check Trackers",
  "rail.configPath": "Config File",

  "hero.start": "Start Calibration",
  "hero.stop": "Stop & Turn Off Bed",
  "hero.simulation": "Simulation",
  "hero.simulationBanner": "Simulation mode active: runs the local physics model at 40x speed with zero real heater commands.",
  "hero.simAmbient": "Sim Ambient",
  "hero.trackerAvg": "Tracker Mean",
  "hero.trackerRange": "Range %{min}-%{max} °C",
  "hero.rate": "Actual / Target Rate",
  "hero.ambientOffset": "Ambient comp %{offset} °C",
  "hero.bed": "Bed Actual / Target",
  "hero.hold": "Hold Dwell Timer",
  "hero.holdPaused": "Paused: %{reason}",
  "hero.eta": "Estimated Left",
  "hero.step": "Stage %{current}/%{total}",
  "hero.safetyConfirmed": "Safety confirmed: M104 S0 and M140 S0 sent and bed target zero verified.",
  "hero.safetyUnconfirmed": "Warning: bed-off confirmation receipt was not observed. Verify the bed is off on the printer screen!",
  "hero.tcalFailed": "Could not send T-Cal auto-off automatically over USB serial. Check the port and retry:",
  "hero.retryTcalOff": "Retry T-Cal Auto-Off",

  "tabs.monitor": "Live Chart",
  "tabs.trackers": "Trackers (%{count})",
  "tabs.profile": "Profile",

  "chart.title": "Live Thermal Curve",
  "chart.subtitle": "Tracker mean & min-max spread band, reference trajectory, bed actual & bed setpoint",
  "chart.emptyTitle": "Waiting for thermal samples",
  "chart.emptyDesc": "Click Start Calibration or enable Simulation to watch closed-loop ramp and hold tracking.",
  "chart.legend.tracker": "Tracker Mean (band = min-max)",
  "chart.legend.target": "Target Trajectory",
  "chart.legend.bedActual": "Bed Actual",
  "chart.legend.bedTarget": "Bed Setpoint",
  "chart.hover": "Time %{time} · Trackers %{mean} °C (%{min}-%{max}) · Target %{target} °C · Bed %{bed} / %{cmd} °C",

  "trackers.title": "Per-Tracker Live Readings",
  "trackers.subtitle": "Click a card before starting to include or exclude it; SlimeNRF firmware discards samples >= 45.0 °C.",
  "trackers.emptyTitle": "No tracker readings yet",
  "trackers.emptyDesc": "Click Check Trackers in the device rail or start Simulation to inspect each tracker.",
  "trackers.selectAll": "Select All",
  "trackers.rssi": "RSSI",
  "trackers.stale": "Stale",
  "trackers.inBand": "In Band",
  "trackers.heating": "Ramping",
  "trackers.excluded": "Excluded",
  "trackers.cardA11y": "Tracker #%{id}, %{temp} °C, %{state}",
  "trackers.magWarn": "Negative temperature detected: magnetic heat beds can invert readings when magnetometer is enabled. Run `send all mag off` first.",

  "profile.mode": "Control Mode",
  "profile.mode.smooth": "Smooth Ramp (Recommended)",
  "profile.mode.step": "Step & Hold",
  "profile.modeDesc.smooth": "Ramps trackers at a steady rate (0.5 °C/min default, well below the 2.4 °C/min firmware discard gate) then holds accurately at the end temperature.",
  "profile.modeDesc.step": "Steps through discrete plateaus and waits for all selected trackers to enter the band before accumulating verified hold time.",
  "profile.startTemp": "Start Temp",
  "profile.endTemp": "End Temp",
  "profile.endTempHelp": "Default 44.5 °C (SlimeNRF T-Cal discards samples >= 45.0 °C).",
  "profile.targetRate": "Target Ramp Rate",
  "profile.targetRateHelp": "Firmware discard limit is 2.4 °C/min; 0.5 °C/min gives clean flushes per 0.5 °C bin.",
  "profile.finalHold": "Final Hold",
  "profile.maxBed": "Bed Safety Cap",
  "profile.stepSize": "Step Size",
  "profile.stepHold": "Step Hold",
  "profile.csvPath": "CSV Log Path (Optional)",
  "profile.csvPlaceholder": "Leave blank to skip CSV logging",
  "profile.csvAuto": "Auto Name",
  "profile.csvBrowse": "Browse…",
  "profile.advanced": "Advanced Thermal & Serial Settings",
  "profile.advancedSummary": "Band ±%{tol} °C · Final min %{min} °C · T-Cal %{tcal}",
  "profile.holdTol": "Hold Band Tolerance",
  "profile.finalMin": "Final Min Per-Tracker",
  "profile.bedTol": "Bed Tracking Tolerance",
  "profile.discoverSec": "Discovery Window",
  "profile.staleSec": "Stale Timeout",
  "profile.staleResetSec": "Stale Reset Limit",
  "profile.trackerIds": "Tracker ID Filter",
  "profile.trackerIdsHelp": "Use all for every active tracker, or comma-separated IDs like 0,1,2.",
  "profile.tcalAutoOff": "Automatically send `send all tcal auto off` after final soak",
  "profile.tcalCommand": "T-Cal Off Command",
  "profile.turnOffHeat": "Turn off bed and nozzle when finished or stopped (strongly recommended)",

  "log.title": "Run Log",
  "log.filter.all": "All",
  "log.filter.events": "Events",
  "log.filter.warnings": "Warnings / Errors",
  "log.copy": "Copy",
  "log.copied": "Copied log to clipboard",
  "log.clear": "Clear",
  "log.empty": "No log entries yet.",

  "dialog.printers.title": "Manage Bambu Printers",
  "dialog.printers.desc": "Saved locally to slime-bed-cal.toml. LAN access codes are never echoed back.",
  "dialog.printers.scan": "Scan LAN Printers",
  "dialog.printers.scanning": "Scanning LAN…",
  "dialog.printers.scanEmpty": "No Bambu printers found on the local network. Ensure LAN Only mode is enabled.",
  "dialog.printers.useFound": "Fill",
  "dialog.printers.addNew": "Add Printer",
  "dialog.printers.edit": "Edit",
  "dialog.printers.delete": "Delete",
  "dialog.printers.id": "ID",
  "dialog.printers.name": "Display Name",
  "dialog.printers.host": "LAN IP / Hostname",
  "dialog.printers.serial": "Serial (optional, auto-detected from TLS)",
  "dialog.printers.serialKeep": "Leave blank to keep saved serial",
  "dialog.printers.accessCode": "LAN Access Code",
  "dialog.printers.accessCodeKeep": "Leave blank to keep stored access code",
  "dialog.printers.hideCode": "Hide access code",
  "dialog.printers.showCode": "Show access code",
  "dialog.printers.port": "MQTT Port",
  "dialog.printers.tlsSystemCa": "System CA",
  "dialog.printers.tlsSelfSigned": "Bambu LAN Self-Signed",
  "dialog.printers.verifyTls": "Verify system CA TLS (keep off for Bambu self-signed certs)",
  "dialog.printers.fingerprint": "Pinned TLS SHA-256 Fingerprint (optional)",
  "dialog.printers.fingerprintPlaceholder": "SHA-256 hex (optional)",
  "dialog.printers.save": "Save Printer",
  "dialog.printers.cancel": "Cancel",
  "dialog.printers.close": "Close",
  "dialog.printers.saved": "Printer configuration saved",
  "dialog.printers.deleted": "Printer removed",
  "dialog.printers.confirmDeleteTitle": "Delete printer?",
  "dialog.printers.confirmDeleteMsg": "Remove \"%{name}\" from the local configuration file.",

  "close.title": "Calibration Task Running",
  "close.message": "Closing now will stop the active run and send M104 S0 / M140 S0 to turn off heat. Stop and exit?",
  "close.stopAndQuit": "Stop & Turn Off Heat",
  "close.keepRunning": "Keep Running",

  "common.on": "On",
  "common.off": "Off",
};

const catalogs: Record<AppLocale, Record<I18nKey, string>> = {
  "zh-Hans": zhHans,
  en,
};

function detectDefaultLocale(): AppLocale {
  try {
    const sys = locale();
    if (sys && sys.toLowerCase().startsWith("zh")) {
      return "zh-Hans";
    }
    if (sys && sys.length > 0) {
      return "en";
    }
  } catch {
    return "zh-Hans";
  }
  return "zh-Hans";
}

export const currentLocale = signal<AppLocale>(detectDefaultLocale());

export function applyLocale(next: AppLocale, persist = true): void {
  currentLocale.set(next);
  setLocale(next === "zh-Hans" ? "zh-CN" : "en");
  if (persist) {
    void Storage.setItem(STORAGE_KEY, next);
  }
}

export async function loadSavedLocale(): Promise<void> {
  try {
    const saved = await Storage.getItem(STORAGE_KEY);
    if (saved === "zh-Hans" || saved === "en") {
      applyLocale(saved, false);
      return;
    }
  } catch {
    // Ignore storage unavailability in tests.
  }
  applyLocale(detectDefaultLocale(), false);
}

export function toggleLocale(): void {
  applyLocale(currentLocale() === "zh-Hans" ? "en" : "zh-Hans");
}

export function tr(key: I18nKey, vars?: Record<string, string | number>): string {
  const dict = catalogs[currentLocale()];
  let text = dict[key] ?? en[key] ?? key;
  if (vars) {
    for (const [k, v] of Object.entries(vars)) {
      text = text.replaceAll(`%{${k}}`, String(v));
    }
  }
  return text;
}

export function trDynamic(key: string): string {
  const dict = catalogs[currentLocale()] as Record<string, string>;
  return dict[key] ?? (en as Record<string, string>)[key] ?? key;
}

export function formatDuration(seconds: number): string {
  const safe = Math.max(0, Math.round(seconds));
  const hrs = Math.floor(safe / 3600);
  const mins = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  if (hrs > 0) {
    return `${hrs}:${pad(mins)}:${pad(secs)}`;
  }
  return `${pad(mins)}:${pad(secs)}`;
}
