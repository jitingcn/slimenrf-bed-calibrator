import type {
  BootstrapState,
  CalibratorTransport,
  DeviceInventory,
  DiscoveredPrinter,
  PrinterSaveRequest,
  PrinterView,
  RunSnapshot,
  StartRunRequest,
} from "./types";

interface NativeSessionLike {
  bootstrap(): Promise<string>;
  scanDevices(): Promise<string>;
  savePrinter(requestJson: string): Promise<string>;
  deletePrinter(selector: string): Promise<string>;
  discoverLanPrinters(port: number): Promise<string>;
  startRun(requestJson: string): Promise<string>;
  stopRun(): Promise<string>;
  shutdown(): Promise<void>;
  onSnapshot(listener: (snapshotJson: string) => void): Promise<() => void>;
}

interface NativeModuleExports {
  BedCalSession: new (configPath?: string | null) => NativeSessionLike;
}

export class NativeCalibratorTransport implements CalibratorTransport {
  readonly kind = "native" as const;
  private sessionPromise: Promise<NativeSessionLike> | null = null;
  private readonly configPath?: string;

  constructor(configPath?: string) {
    this.configPath = configPath;
  }

  private async getSession(): Promise<NativeSessionLike> {
    if (!this.sessionPromise) {
      this.sessionPromise = (async () => {
        const mod = (await import("bedcal-native")) as unknown as NativeModuleExports;
        return new mod.BedCalSession(this.configPath ?? null);
      })();
    }
    return this.sessionPromise;
  }

  async bootstrap(): Promise<BootstrapState> {
    const s = await this.getSession();
    return JSON.parse(await s.bootstrap()) as BootstrapState;
  }

  async scanDevices(): Promise<DeviceInventory> {
    const s = await this.getSession();
    return JSON.parse(await s.scanDevices()) as DeviceInventory;
  }

  async savePrinter(req: PrinterSaveRequest): Promise<PrinterView[]> {
    const s = await this.getSession();
    return JSON.parse(await s.savePrinter(JSON.stringify(req))) as PrinterView[];
  }

  async deletePrinter(selector: string): Promise<PrinterView[]> {
    const s = await this.getSession();
    return JSON.parse(await s.deletePrinter(selector)) as PrinterView[];
  }

  async discoverLanPrinters(port = 8883): Promise<DiscoveredPrinter[]> {
    const s = await this.getSession();
    return JSON.parse(await s.discoverLanPrinters(port)) as DiscoveredPrinter[];
  }

  async startRun(req: StartRunRequest): Promise<RunSnapshot> {
    const s = await this.getSession();
    return JSON.parse(await s.startRun(JSON.stringify(req))) as RunSnapshot;
  }

  async stopRun(): Promise<RunSnapshot> {
    const s = await this.getSession();
    return JSON.parse(await s.stopRun()) as RunSnapshot;
  }

  async shutdown(): Promise<void> {
    if (!this.sessionPromise) return;
    const s = await this.sessionPromise;
    await s.shutdown();
  }

  subscribe(listener: (snapshot: RunSnapshot) => void): () => void {
    let active = true;
    let stopHandle: (() => void) | null = null;

    void this.getSession().then(async (session) => {
      if (!active) return;
      const stop = await session.onSnapshot((json) => {
        if (!active) return;
        try {
          listener(JSON.parse(json) as RunSnapshot);
        } catch {
          return;
        }
      });
      if (!active) {
        stop();
      } else {
        stopHandle = stop;
      }
    });

    return () => {
      active = false;
      stopHandle?.();
      stopHandle = null;
    };
  }
}

