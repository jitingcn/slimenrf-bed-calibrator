export type CalibrationMode = "smoothRamp" | "stepHold";

export type RunAction =
  | "printerStatus"
  | "readTemp"
  | "calibrate"
  | "setBed"
  | "ramp"
  | "sendTcalOff";

export type RunStatus =
  | "idle"
  | "running"
  | "stopping"
  | "succeeded"
  | "failed"
  | "cancelled";

export type CalibrationPhase =
  | "idle"
  | "discovering"
  | "connecting"
  | "ramping"
  | "holding"
  | "pausedStale"
  | "finalHold"
  | "sendingTcalOff"
  | "coolingDown"
  | "completed"
  | "stopped"
  | "failed";

export type LogLevel = "info" | "event" | "warn" | "error";

export interface HidSelector {
  deviceIndex?: number | null;
  serial?: string | null;
  path?: string | null;
}

export interface HidDeviceInfo {
  index: number;
  maskedPath: string;
  interfaceNumber: number;
  usagePage: number;
  usage: number;
  product: string;
  maskedSerial: string;
}

export interface SerialPortEntry {
  port: string;
  label: string;
  isSlimenrf: boolean;
  maskedSerial: string | null;
}

export interface DeviceInventory {
  hidReceivers: HidDeviceInfo[];
  serialPorts: SerialPortEntry[];
}

export interface PrinterView {
  selector: string;
  id: string | null;
  name: string | null;
  host: string | null;
  maskedSerial: string | null;
  port: number;
  hasAccessCode: boolean;
  verifyTls: boolean;
  tlsFingerprint: string | null;
}

export interface PrinterSaveRequest {
  existingSelector: string | null;
  id: string | null;
  name: string | null;
  host: string | null;
  serial: string | null;
  accessCode: string | null;
  port: number;
  verifyTls: boolean;
  tlsFingerprint: string | null;
}

export interface DiscoveredPrinter {
  host: string;
  maskedSerial: string;
  port: number;
  maskedFingerprint: string | null;
  source: string;
}

export interface CalibrationProfile {
  mode: CalibrationMode;
  startTempC: number;
  endTempC: number;
  targetRateCPerMin: number;
  maxBedTempC: number;
  stepTempC: number;
  stepHoldSeconds: number;
  holdToleranceC: number;
  finalHoldSeconds: number;
  finalTrackerMinC: number;
  finalBedTrackingToleranceC: number;
  finalBedMinOverrideC: number | null;
  finalTcalAutoOff: boolean;
  tcalOffCommand: string;
  receiverSerialPort: string;
  receiverSerialBaud: number;
  trackerIds: string;
  discoverSeconds: number;
  staleSeconds: number;
  staleResetSeconds: number;
  csvPath: string | null;
  turnOffHeatOnFinish: boolean;
  hidSelector: HidSelector;
  simAmbientC: number;
}

export interface TrackerSnapshot {
  trackerId: number;
  tempC: number;
  packetType: number;
  rssi: number;
  ageSeconds: number;
  stale: boolean;
  selected: boolean;
  inBand: boolean;
}

export interface ChartPoint {
  elapsedS: number;
  trackerMeanC: number;
  trackerMinC: number;
  trackerMaxC: number;
  targetTempC: number;
  bedActualC: number | null;
  bedTargetC: number;
  rateCPerMin: number | null;
}

export interface LogEntry {
  seq: number;
  time: string;
  level: LogLevel;
  text: string;
}

export interface RunSnapshot {
  status: RunStatus;
  action: RunAction | null;
  phase: CalibrationPhase;
  dryRun: boolean;
  messageKey: string;
  messageDetail: string | null;
  elapsedSeconds: number;
  etaSeconds: number | null;
  progressPercent: number | null;
  currentStepIndex: number | null;
  totalSteps: number | null;
  stageTargetC: number | null;
  referenceTempC: number | null;
  endTempC: number | null;
  trackerMeanC: number | null;
  trackerMinC: number | null;
  trackerMaxC: number | null;
  measuredRateCPerMin: number | null;
  targetRateCPerMin: number | null;
  ambientOffsetC: number | null;
  bedActualC: number | null;
  bedTargetC: number | null;
  holdElapsedSeconds: number;
  holdTargetSeconds: number;
  holdPaused: boolean;
  holdPauseReason: string | null;
  bedOffConfirmed: boolean | null;
  tcalOffFailed: boolean;
  trackers: TrackerSnapshot[];
  chart: ChartPoint[];
  logs: LogEntry[];
}

export interface StartRunRequest {
  action: RunAction;
  printerSelector: string | null;
  dryRun: boolean;
  readSeconds: number;
  setBedTempC: number | null;
  profile: CalibrationProfile;
}

export interface BootstrapState {
  configPath: string;
  printers: PrinterView[];
  defaults: CalibrationProfile;
  devices: DeviceInventory;
  run: RunSnapshot;
}

export interface CalibratorTransport {
  readonly kind: "native" | "web";
  bootstrap(): Promise<BootstrapState>;
  scanDevices(): Promise<DeviceInventory>;
  savePrinter(req: PrinterSaveRequest): Promise<PrinterView[]>;
  deletePrinter(selector: string): Promise<PrinterView[]>;
  discoverLanPrinters(port?: number): Promise<DiscoveredPrinter[]>;
  startRun(req: StartRunRequest): Promise<RunSnapshot>;
  stopRun(): Promise<RunSnapshot>;
  shutdown(): Promise<void>;
  subscribe(listener: (snapshot: RunSnapshot) => void): () => void;
}

export function defaultProfile(): CalibrationProfile {
  return {
    mode: "smoothRamp",
    startTempC: 25.0,
    endTempC: 44.5,
    targetRateCPerMin: 0.5,
    maxBedTempC: 60,
    stepTempC: 2.0,
    stepHoldSeconds: 120,
    holdToleranceC: 0.5,
    finalHoldSeconds: 180,
    finalTrackerMinC: 43.0,
    finalBedTrackingToleranceC: 1.0,
    finalBedMinOverrideC: null,
    finalTcalAutoOff: true,
    tcalOffCommand: "send all tcal auto off",
    receiverSerialPort: "",
    receiverSerialBaud: 115200,
    trackerIds: "all",
    discoverSeconds: 5.0,
    staleSeconds: 6.0,
    staleResetSeconds: 20.0,
    csvPath: null,
    turnOffHeatOnFinish: true,
    hidSelector: {},
    simAmbientC: 22.0,
  };
}

export function defaultRunSnapshot(): RunSnapshot {
  return {
    status: "idle",
    action: null,
    phase: "idle",
    dryRun: false,
    messageKey: "status.ready",
    messageDetail: null,
    elapsedSeconds: 0,
    etaSeconds: null,
    progressPercent: null,
    currentStepIndex: null,
    totalSteps: null,
    stageTargetC: null,
    referenceTempC: null,
    endTempC: null,
    trackerMeanC: null,
    trackerMinC: null,
    trackerMaxC: null,
    measuredRateCPerMin: null,
    targetRateCPerMin: null,
    ambientOffsetC: null,
    bedActualC: null,
    bedTargetC: null,
    holdElapsedSeconds: 0,
    holdTargetSeconds: 0,
    holdPaused: false,
    holdPauseReason: null,
    bedOffConfirmed: null,
    tcalOffFailed: false,
    trackers: [],
    chart: [],
    logs: [],
  };
}
