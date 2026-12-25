import {
  batch,
  Clipboard,
  computed,
  setColorScheme,
  signal,
  Storage,
} from "nsh";

import {
  defaultProfile,
  defaultRunSnapshot,
  getTransport,
  type CalibrationProfile,
  type DeviceInventory,
  type DiscoveredPrinter,
  type LogEntry,
  type PrinterSaveRequest,
  type PrinterView,
  type RunAction,
  type RunSnapshot,
} from "../transport";
import type { ToastTone } from "../ui";
import { loadSavedLocale, tr } from "./i18n";

export type ThemePreference = "system" | "light" | "dark";
export type WorkspaceTab = "monitor" | "trackers" | "profile";
export type LogFilter = "all" | "events" | "warnings";

export interface AppToast {
  id: number;
  tone: ToastTone;
  title: string;
  description?: string;
}

const THEME_STORAGE_KEY = "bedcal.theme";

let toastSeq = 0;

export const themePreference = signal<ThemePreference>("system");
export const bootError = signal<string | null>(null);
export const configPath = signal("");

export const printers = signal<PrinterView[]>([]);
export const selectedPrinter = signal<string | null>(null);

export const devices = signal<DeviceInventory>({
  hidReceivers: [],
  serialPorts: [],
});
export const scanningDevices = signal(false);

export const discoveringLan = signal(false);
export const discoveredPrinters = signal<DiscoveredPrinter[]>([]);
export const lanScanCompleted = signal(false);

export const dryRun = signal(false);
export const profile = signal<CalibrationProfile>(defaultProfile());
export const snapshot = signal<RunSnapshot>(defaultRunSnapshot());

export const activeWorkspaceTab = signal<WorkspaceTab>("monitor");
export const logFilter = signal<LogFilter>("all");
export const clearedLogSeq = signal(0);

export const showPrinterDialog = signal(false);
export const showDeviceSheet = signal(false);
export const showGallery = signal(false);
export const toasts = signal<AppToast[]>([]);

export const isBusy = computed(() => {
  const s = snapshot().status;
  return s === "running" || s === "stopping";
});

export const filteredLogs = computed<LogEntry[]>(() => {
  const minSeq = clearedLogSeq();
  const mode = logFilter();
  return snapshot().logs.filter((entry) => {
    if (entry.seq <= minSeq) return false;
    if (mode === "events") {
      return entry.level === "event" || entry.level === "warn" || entry.level === "error";
    }
    if (mode === "warnings") {
      return entry.level === "warn" || entry.level === "error";
    }
    return true;
  });
});

export function pushToast(tone: ToastTone, title: string, description?: string): void {
  const id = ++toastSeq;
  toasts.update((list) => [...list.slice(-3), { id, tone, title, description }]);
  setTimeout(() => {
    dismissToast(id);
  }, 4200);
}

export function dismissToast(id: number): void {
  toasts.update((list) => list.filter((item) => item.id !== id));
}

export function applyThemePreference(next: ThemePreference, persist = true): void {
  themePreference.set(next);
  setColorScheme(next);
  if (persist) {
    void Storage.setItem(THEME_STORAGE_KEY, next);
  }
}

export function cycleThemePreference(): void {
  const cur = themePreference();
  const next: ThemePreference =
    cur === "system" ? "light" : cur === "light" ? "dark" : "system";
  applyThemePreference(next);
}

export function updateProfile(patch: Partial<CalibrationProfile>): void {
  profile.update((prev) => ({ ...prev, ...patch }));
}

export function suggestCsvFilename(): void {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  const stamp = `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}_${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`;
  updateProfile({ csvPath: `temp_cal_${stamp}.csv` });
}

export function toggleTrackerInProfile(trackerId: number): void {
  if (isBusy()) return;
  const allTrackers = snapshot().trackers;
  if (allTrackers.length === 0) return;
  const allIds = allTrackers.map((t) => t.trackerId).sort((a, b) => a - b);
  const currentRaw = profile().trackerIds.trim();
  const currentSet = new Set<number>(
    currentRaw === "" || currentRaw.toLowerCase() === "all"
      ? allIds
      : currentRaw
          .split(",")
          .map((s) => Number.parseInt(s.trim(), 10))
          .filter((n) => Number.isInteger(n) && n >= 0 && n <= 255),
  );
  if (currentSet.has(trackerId)) {
    if (currentSet.size <= 1) return;
    currentSet.delete(trackerId);
  } else {
    currentSet.add(trackerId);
  }
  const nextIds = [...currentSet].sort((a, b) => a - b);
  const allSelected = allIds.every((id) => currentSet.has(id));
  updateProfile({ trackerIds: allSelected ? "all" : nextIds.join(",") });
}

export function isTrackerSelectedInDraft(trackerId: number): boolean {
  const raw = profile().trackerIds.trim();
  if (raw === "" || raw.toLowerCase() === "all") return true;
  return raw
    .split(",")
    .map((s) => Number.parseInt(s.trim(), 10))
    .includes(trackerId);
}

export function selectAllTrackers(): void {
  if (isBusy()) return;
  updateProfile({ trackerIds: "all" });
}

export function clearVisibleLogs(): void {
  const logs = snapshot().logs;
  const lastSeq = logs.length > 0 ? logs[logs.length - 1].seq : 0;
  clearedLogSeq.set(lastSeq);
}

export async function copyVisibleLogs(): Promise<void> {
  const lines = filteredLogs().map((e) => `[${e.time}] ${e.text}`);
  if (lines.length === 0) return;
  try {
    await Clipboard.writeText(lines.join("\n"));
    pushToast("success", tr("log.copied"));
  } catch (err) {
    pushToast("danger", String(err));
  }
}

export async function refreshLocalDevices(): Promise<void> {
  scanningDevices.set(true);
  try {
    const inv = await getTransport().scanDevices();
    devices.set(inv);
    if (!profile().receiverSerialPort) {
      const likely = inv.serialPorts.find((p) => p.isSlimenrf);
      if (likely) {
        updateProfile({ receiverSerialPort: likely.port });
      }
    }
  } catch (err) {
    pushToast("danger", String(err));
  } finally {
    scanningDevices.set(false);
  }
}

export async function scanLanPrinters(port = 8883): Promise<void> {
  discoveringLan.set(true);
  lanScanCompleted.set(false);
  try {
    const found = await getTransport().discoverLanPrinters(port);
    batch(() => {
      discoveredPrinters.set(found);
      lanScanCompleted.set(true);
    });
  } catch (err) {
    pushToast("danger", String(err));
  } finally {
    discoveringLan.set(false);
  }
}

export async function savePrinterConfig(req: PrinterSaveRequest): Promise<boolean> {
  try {
    const list = await getTransport().savePrinter(req);
    batch(() => {
      printers.set(list);
      const preferred = req.id?.trim() || req.name?.trim() || list[0]?.selector || null;
      if (preferred && list.some((p) => p.selector === preferred)) {
        selectedPrinter.set(preferred);
      } else if (!selectedPrinter() && list[0]) {
        selectedPrinter.set(list[0].selector);
      }
    });
    pushToast("success", tr("dialog.printers.saved"));
    return true;
  } catch (err) {
    pushToast("danger", String(err));
    return false;
  }
}

export async function deletePrinterConfig(selector: string): Promise<boolean> {
  try {
    const list = await getTransport().deletePrinter(selector);
    batch(() => {
      printers.set(list);
      if (selectedPrinter() === selector) {
        selectedPrinter.set(list[0]?.selector ?? null);
      }
    });
    pushToast("info", tr("dialog.printers.deleted"));
    return true;
  } catch (err) {
    pushToast("danger", String(err));
    return false;
  }
}

export async function startEngineAction(
  action: RunAction,
  options?: { readSeconds?: number },
): Promise<void> {
  try {
    clearedLogSeq.set(0);
    const snap = await getTransport().startRun({
      action,
      printerSelector: selectedPrinter(),
      dryRun: dryRun(),
      readSeconds: options?.readSeconds ?? 8.0,
      setBedTempC: null,
      profile: profile(),
    });
    snapshot.set(snap);
    if (action === "calibrate") {
      activeWorkspaceTab.set("monitor");
    } else if (action === "readTemp") {
      activeWorkspaceTab.set("trackers");
    }
  } catch (err) {
    pushToast("danger", String(err));
  }
}

export async function stopActiveTask(): Promise<void> {
  try {
    const snap = await getTransport().stopRun();
    snapshot.set(snap);
  } catch (err) {
    pushToast("danger", String(err));
  }
}

export async function shutdownBackend(): Promise<void> {
  try {
    await getTransport().shutdown();
  } catch {
    return;
  }
}

export function initAppStore(): () => void {
  let active = true;

  void (async () => {
    await loadSavedLocale();
    try {
      const savedTheme = await Storage.getItem(THEME_STORAGE_KEY);
      if (savedTheme === "system" || savedTheme === "light" || savedTheme === "dark") {
        applyThemePreference(savedTheme, false);
      }
    } catch {
      // Storage unavailable in minimal test environments.
    }

    try {
      const boot = await getTransport().bootstrap();
      if (!active) return;
      batch(() => {
        configPath.set(boot.configPath);
        printers.set(boot.printers);
        selectedPrinter.set(boot.printers[0]?.selector ?? null);
        devices.set(boot.devices);
        const initialProfile = { ...boot.defaults };
        if (!initialProfile.receiverSerialPort) {
          const likely = boot.devices.serialPorts.find((p) => p.isSlimenrf);
          if (likely) {
            initialProfile.receiverSerialPort = likely.port;
          }
        }
        profile.set(initialProfile);
        snapshot.set(boot.run);
        bootError.set(null);
      });
    } catch (err) {
      if (!active) return;
      bootError.set(String(err));
    }
  })();

  const unsubscribe = getTransport().subscribe((nextSnap) => {
    if (!active) return;
    snapshot.set(nextSnap);
  });

  return () => {
    active = false;
    unsubscribe();
  };
}
