"use strict";

const STORAGE_KEY = "slimenrf-bed-cal-locale";
const ZH = "zh-CN";
const EN = "en";

const catalogs = {
  [ZH]: {
    "app.title": "SlimeNRF 热床校准",
    "language.switch": "切换为英文",
    "skip.workspace": "跳到校准工作区",
    "brand.subtitle": "热床温度校准",
    "status.ready": "准备就绪",
    "elapsed.label": "任务耗时",
    "device.kicker": "设备",
    "device.printer": "打印机",
    "device.refresh": "刷新设备",
    "device.add": "新增打印机",
    "device.current": "当前设备",
    "device.unconfigured": "未配置",
    "device.name": "名称",
    "device.id": "ID",
    "device.host": "IP 地址",
    "device.autoDiscover": "自动发现",
    "device.accessCode": "LAN 访问码",
    "device.showAccessCode": "显示访问码",
    "device.hideAccessCode": "隐藏访问码",
    "device.connection": "连接设置",
    "device.mqttPort": "MQTT 端口",
    "device.verifyCa": "验证公共 CA 证书",
    "device.fingerprint": "证书指纹",
    "device.save": "保存设备",
    "device.delete": "删除",
    "device.saved": "已保存",
    "checks.kicker": "检测",
    "checks.status": "设备状态",
    "checks.printer": "检测打印机",
    "checks.trackers": "读取追踪器",
    "config.title": "配置文件",
    "task.kicker": "当前任务",
    "task.control": "校准控制",
    "task.stage": "阶段",
    "task.waiting": "待启动",
    "task.progress": "校准进度",
    "settings.kicker": "参数",
    "settings.range": "温度范围",
    "settings.simulation": "模拟运行",
    "settings.start": "起始温度",
    "settings.end": "结束温度",
    "settings.hold": "保温时间",
    "settings.seconds": "秒",
    "settings.trackerIds": "追踪器 ID",
    "settings.csv": "CSV 输出",
    "settings.advanced": "高级校准参数",
    "settings.tolerance": "温差容限",
    "settings.discovery": "发现时间",
    "settings.finalTracker": "最终追踪器温度",
    "settings.finalHold": "最终保温时间",
    "settings.receiverSerial": "接收器串口",
    "settings.adaptive": "自适应热床升温",
    "settings.finalTcal": "完成后停止 T-Cal",
    "actions.start": "开始校准",
    "actions.stop": "停止并关闭热床",
    "log.kicker": "实时输出",
    "log.title": "运行日志",
    "log.copy": "复制日志",
    "log.clear": "清空日志显示",
    "log.waiting": "等待任务",
    "log.waitingNew": "等待新日志",
    "notification.close": "关闭通知",
    "validation.accessCode": "请输入 LAN 访问码",
    "validation.endBeforeStart": "结束温度不能低于起始温度",
    "validation.checkCalibration": "请检查校准参数",
    "validation.checkDevice": "请检查设备配置",
    "validation.required": "请填写此项",
    "validation.minimum": "不能低于 {value}",
    "validation.maximum": "不能高于 {value}",
    "validation.validNumber": "请输入有效数值",
    "validation.validValue": "请输入有效值",
    "notice.refreshed": "设备列表已刷新",
    "notice.saved": "设备配置已保存",
    "notice.deleted": "设备已删除",
    "notice.confirmDelete": "删除 {name}？",
    "notice.logCopied": "日志已复制",
    "notice.clipboardFailed": "无法访问剪贴板",
    "run.idle": "空闲",
    "run.running": "运行中",
    "run.stopping": "停止中",
    "run.succeeded": "已完成",
    "run.failed": "失败",
    "run.cancelled": "已停止",
    "stage.failed": "失败",
    "stage.succeeded": "完成",
    "stage.cancelled": "已停止",
    "stage.printerStatus": "连接检测",
    "stage.readTemp": "读取温度",
    "stage.calibrate": "准备校准",
    "backend.startPrinter": "正在检测打印机",
    "backend.startTrackers": "正在读取追踪器温度",
    "backend.startCalibration": "正在准备校准",
    "backend.printerOk": "打印机连接正常",
    "backend.trackersDone": "追踪器温度读取完成",
    "backend.calibrationDone": "校准完成，热床已关闭",
    "backend.stopping": "正在停止并关闭热床",
    "backend.cancelled": "已停止，热床已关闭",
    "backend.calibrating": "正在校准 {target}°C / {end}°C",
    "backend.noReceiver": "未找到 SlimeNRF 接收器。请连接接收器并检查 HID 权限。",
    "backend.noPrinter": "未找到打印机。请确认打印机处于 LAN 模式，或填写 IP 地址。",
    "backend.invalidRequest": "请求参数无效，请检查填写内容",
    "backend.nameOrId": "打印机名称或 ID 至少填写一个",
    "backend.selectPrinter": "请先选择打印机",
    "backend.busy": "已有硬件任务正在运行",
    "backend.inactive": "当前没有正在运行的硬件任务",
    "backend.printerFailed": "打印机连接失败：{detail}",
    "backend.configFailed": "打印机配置错误：{detail}",
    "backend.csvFailed": "无法写入 CSV：{detail}",
    "backend.serialFailed": "接收器串口操作失败：{detail}",
    "backend.parametersFailed": "校准参数错误：{detail}",
    "backend.configFile": "无法读取或写入配置文件：{path}",
    "backend.printerNotFound": "未找到打印机配置：{selector}",
    "backend.selectorMultiple": "打印机选择器匹配到多个配置：{selector}",
    "backend.selectorDuplicate": "打印机选择器已被使用：{selector}",
    "backend.multiplePrinters": "配置了多台打印机，请选择一台",
  },
  [EN]: {
    "app.title": "SlimeNRF Bed Calibrator",
    "language.switch": "Switch to Chinese",
    "skip.workspace": "Skip to calibration workspace",
    "brand.subtitle": "Heat-bed temperature calibration",
    "status.ready": "Ready",
    "elapsed.label": "Task elapsed time",
    "device.kicker": "Devices",
    "device.printer": "Printer",
    "device.refresh": "Refresh devices",
    "device.add": "Add printer",
    "device.current": "Current device",
    "device.unconfigured": "Not configured",
    "device.name": "Name",
    "device.id": "ID",
    "device.host": "IP address",
    "device.autoDiscover": "Auto-discover",
    "device.accessCode": "LAN access code",
    "device.showAccessCode": "Show access code",
    "device.hideAccessCode": "Hide access code",
    "device.connection": "Connection settings",
    "device.mqttPort": "MQTT port",
    "device.verifyCa": "Verify public CA certificate",
    "device.fingerprint": "Certificate fingerprint",
    "device.save": "Save device",
    "device.delete": "Delete",
    "device.saved": "Saved",
    "checks.kicker": "Checks",
    "checks.status": "Device status",
    "checks.printer": "Test printer",
    "checks.trackers": "Read trackers",
    "config.title": "Configuration file",
    "task.kicker": "Current task",
    "task.control": "Calibration control",
    "task.stage": "Stage",
    "task.waiting": "Not started",
    "task.progress": "Calibration progress",
    "settings.kicker": "Parameters",
    "settings.range": "Temperature range",
    "settings.simulation": "Simulation",
    "settings.start": "Start temperature",
    "settings.end": "End temperature",
    "settings.hold": "Hold time",
    "settings.seconds": "s",
    "settings.trackerIds": "Tracker IDs",
    "settings.csv": "CSV output",
    "settings.advanced": "Advanced calibration settings",
    "settings.tolerance": "Temperature tolerance",
    "settings.discovery": "Discovery time",
    "settings.finalTracker": "Final tracker temperature",
    "settings.finalHold": "Final hold time",
    "settings.receiverSerial": "Receiver serial port",
    "settings.adaptive": "Adaptive bed heating",
    "settings.finalTcal": "Stop T-Cal when complete",
    "actions.start": "Start calibration",
    "actions.stop": "Stop and turn off bed",
    "log.kicker": "Live output",
    "log.title": "Run log",
    "log.copy": "Copy log",
    "log.clear": "Clear log display",
    "log.waiting": "Waiting for a task",
    "log.waitingNew": "Waiting for new log entries",
    "notification.close": "Close notification",
    "validation.accessCode": "Enter the LAN access code",
    "validation.endBeforeStart": "End temperature cannot be below start temperature",
    "validation.checkCalibration": "Check the calibration parameters",
    "validation.checkDevice": "Check the device configuration",
    "validation.required": "Complete this field",
    "validation.minimum": "Must be at least {value}",
    "validation.maximum": "Must be no more than {value}",
    "validation.validNumber": "Enter a valid number",
    "validation.validValue": "Enter a valid value",
    "notice.refreshed": "Device list refreshed",
    "notice.saved": "Device configuration saved",
    "notice.deleted": "Device deleted",
    "notice.confirmDelete": "Delete {name}?",
    "notice.logCopied": "Log copied",
    "notice.clipboardFailed": "Clipboard access failed",
    "run.idle": "Idle",
    "run.running": "Running",
    "run.stopping": "Stopping",
    "run.succeeded": "Completed",
    "run.failed": "Failed",
    "run.cancelled": "Stopped",
    "stage.failed": "Failed",
    "stage.succeeded": "Complete",
    "stage.cancelled": "Stopped",
    "stage.printerStatus": "Connection test",
    "stage.readTemp": "Reading temperatures",
    "stage.calibrate": "Preparing calibration",
    "backend.startPrinter": "Testing printer",
    "backend.startTrackers": "Reading tracker temperatures",
    "backend.startCalibration": "Preparing calibration",
    "backend.printerOk": "Printer connection is healthy",
    "backend.trackersDone": "Tracker temperature reading complete",
    "backend.calibrationDone": "Calibration complete; bed turned off",
    "backend.stopping": "Stopping and turning off the bed",
    "backend.cancelled": "Stopped; bed turned off",
    "backend.calibrating": "Calibrating {target}°C / {end}°C",
    "backend.noReceiver": "No SlimeNRF receiver found. Connect it and check HID permissions.",
    "backend.noPrinter": "No printer found. Enable LAN mode or enter its IP address.",
    "backend.invalidRequest": "Invalid request. Check the entered values.",
    "backend.nameOrId": "Enter at least a printer name or ID",
    "backend.selectPrinter": "Select a printer first",
    "backend.busy": "Another hardware task is already running",
    "backend.inactive": "There is no active hardware task",
    "backend.printerFailed": "Printer connection failed: {detail}",
    "backend.configFailed": "Printer configuration error: {detail}",
    "backend.csvFailed": "Could not write CSV: {detail}",
    "backend.serialFailed": "Receiver serial operation failed: {detail}",
    "backend.parametersFailed": "Calibration parameter error: {detail}",
    "backend.configFile": "Could not read or write configuration file: {path}",
    "backend.printerNotFound": "Printer configuration not found: {selector}",
    "backend.selectorMultiple": "Printer selector matches multiple configurations: {selector}",
    "backend.selectorDuplicate": "Printer selector is already configured: {selector}",
    "backend.multiplePrinters": "Multiple printers are configured; select one",
  },
};

const exactBackendMessages = new Map([
  ["准备就绪", "status.ready"],
  ["正在检测打印机", "backend.startPrinter"],
  ["正在读取追踪器温度", "backend.startTrackers"],
  ["正在准备校准", "backend.startCalibration"],
  ["打印机连接正常", "backend.printerOk"],
  ["追踪器温度读取完成", "backend.trackersDone"],
  ["校准完成, 热床已关闭", "backend.calibrationDone"],
  ["正在停止并关闭热床", "backend.stopping"],
  ["已停止, 热床已关闭", "backend.cancelled"],
  ["请求参数无效, 请检查填写内容", "backend.invalidRequest"],
  ["结束温度不能低于起始温度", "validation.endBeforeStart"],
  ["打印机名称或 ID 至少填写一个", "backend.nameOrId"],
  ["请先选择打印机", "backend.selectPrinter"],
  ["another hardware task is already running", "backend.busy"],
  ["there is no active hardware task", "backend.inactive"],
]);

const prefixedBackendMessages = [
  ["打印机连接失败: ", "backend.printerFailed"],
  ["打印机连接失败：", "backend.printerFailed"],
  ["Printer connection failed: ", "backend.printerFailed"],
  ["打印机配置错误: ", "backend.configFailed"],
  ["打印机配置错误：", "backend.configFailed"],
  ["Printer configuration error: ", "backend.configFailed"],
  ["无法写入 CSV: ", "backend.csvFailed"],
  ["无法写入 CSV：", "backend.csvFailed"],
  ["Could not write CSV: ", "backend.csvFailed"],
  ["接收器串口操作失败: ", "backend.serialFailed"],
  ["接收器串口操作失败：", "backend.serialFailed"],
  ["Receiver serial operation failed: ", "backend.serialFailed"],
  ["校准参数错误: ", "backend.parametersFailed"],
  ["校准参数错误：", "backend.parametersFailed"],
  ["Calibration parameter error: ", "backend.parametersFailed"],
];

let currentLocale = resolveInitialLocale();

function resolveInitialLocale() {
  const saved = window.localStorage.getItem(STORAGE_KEY);
  if (saved === ZH || saved === EN) return saved;
  return window.navigator.language.toLowerCase().startsWith("zh") ? ZH : EN;
}

function interpolate(template, parameters) {
  return template.replace(/\{(\w+)\}/g, (_match, name) => String(parameters[name] ?? ""));
}

export function t(key, parameters = {}) {
  const template = catalogs[currentLocale][key] ?? catalogs[EN][key] ?? key;
  return interpolate(template, parameters);
}

export function translateBackendMessage(message) {
  for (const catalog of Object.values(catalogs)) {
    const localizedEntry = Object.entries(catalog).find(([, value]) => value === message);
    if (localizedEntry) return t(localizedEntry[0]);
  }
  const exactKey = exactBackendMessages.get(message);
  if (exactKey) return t(exactKey);
  const boundedValue = /^(?:不能低于|Must be at least) (.+)$/.exec(message);
  if (boundedValue) return t("validation.minimum", { value: boundedValue[1] });
  const maximumValue = /^(?:不能高于|Must be no more than) (.+)$/.exec(message);
  if (maximumValue) return t("validation.maximum", { value: maximumValue[1] });
  const localizedConfigFile = /^(?:无法读取或写入配置文件：|Could not read or write configuration file: )(.+)$/.exec(message);
  if (localizedConfigFile) return t("backend.configFile", { path: localizedConfigFile[1] });
  const localizedPrinterNotFound = /^(?:未找到打印机配置：|Printer configuration not found: )(.+)$/.exec(message);
  if (localizedPrinterNotFound) return t("backend.printerNotFound", { selector: localizedPrinterNotFound[1] });
  const localizedSelectorMultiple =
    /^(?:打印机选择器匹配到多个配置：|Printer selector matches multiple configurations: )(.+)$/.exec(message);
  if (localizedSelectorMultiple) return t("backend.selectorMultiple", { selector: localizedSelectorMultiple[1] });
  const localizedSelectorDuplicate =
    /^(?:打印机选择器已被使用：|Printer selector is already configured: )(.+)$/.exec(message);
  if (localizedSelectorDuplicate) return t("backend.selectorDuplicate", { selector: localizedSelectorDuplicate[1] });
  const configFile = /^config (.+) failed: .+$/.exec(message);
  if (configFile) return t("backend.configFile", { path: configFile[1] });
  const printerNotFound = /^printer config failed: printer (.+?) was not found(?:;.*)?$/.exec(message);
  if (printerNotFound) return t("backend.printerNotFound", { selector: printerNotFound[1] });
  const selectorMultiple = /^printer config failed: printer selector (.+?) matches multiple configured printers$/.exec(message);
  if (selectorMultiple) return t("backend.selectorMultiple", { selector: selectorMultiple[1] });
  const selectorDuplicate = /^printer config failed: printer selector (.+?) is already configured$/.exec(message);
  if (selectorDuplicate) return t("backend.selectorDuplicate", { selector: selectorDuplicate[1] });
  if (message.startsWith("printer config failed: multiple printers configured")) return t("backend.multiplePrinters");
  if (message === "printer config failed: a printer id or name is required") return t("backend.nameOrId");
  const calibration = /^正在校准 (\d+)C \/ (\d+)C$/.exec(message);
  if (calibration) return t("backend.calibrating", { target: calibration[1], end: calibration[2] });
  for (const [prefix, key] of prefixedBackendMessages) {
    if (message.startsWith(prefix)) {
      return t(key, { detail: translateBackendMessage(message.slice(prefix.length)) });
    }
  }
  if (message.includes("未找到 SlimeNRF 接收器")) return t("backend.noReceiver");
  if (message.includes("未找到打印机")) return t("backend.noPrinter");
  return message;
}

function translateDocument() {
  document.documentElement.lang = currentLocale;
  document.querySelectorAll("[data-i18n]").forEach((element) => {
    element.textContent = t(element.dataset.i18n);
  });
  const translatedAttributes = [
    ["aria-label", "i18nAriaLabel"],
    ["title", "i18nTitle"],
    ["placeholder", "i18nPlaceholder"],
  ];
  for (const [attribute, dataKey] of translatedAttributes) {
    document.querySelectorAll(`[data-i18n-${attribute}]`).forEach((element) => {
      element.setAttribute(attribute, t(element.dataset[dataKey]));
    });
  }
  const toggle = document.getElementById("language-toggle");
  toggle.textContent = currentLocale === ZH ? "EN" : "中文";
  toggle.setAttribute("aria-label", t("language.switch"));
  toggle.title = t("language.switch");
}

export function setLocale(locale) {
  const nextLocale = locale === ZH ? ZH : EN;
  if (nextLocale === currentLocale) return;
  currentLocale = nextLocale;
  window.localStorage.setItem(STORAGE_KEY, currentLocale);
  translateDocument();
  window.dispatchEvent(new CustomEvent("languagechange"));
}

export function initI18n() {
  translateDocument();
  document.getElementById("language-toggle").addEventListener("click", () => {
    setLocale(currentLocale === ZH ? EN : ZH);
  });
}
