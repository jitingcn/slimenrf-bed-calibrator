import { host } from "nsh";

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

function resolveBaseOrigin(explicitOrigin?: string): string {
  if (explicitOrigin) return explicitOrigin.replace(/\/$/, "");
  const paramOrigin = host.params?.apiOrigin;
  if (typeof paramOrigin === "string" && paramOrigin.length > 0) {
    return paramOrigin.replace(/\/$/, "");
  }
  const loc = (globalThis as { location?: { origin?: string } }).location;
  if (loc?.origin && loc.origin !== "null") {
    return loc.origin.replace(/\/$/, "");
  }
  return "http://127.0.0.1:8765";
}

function resolveWsUrl(baseOrigin: string): string {
  const wsOrigin = baseOrigin.replace(/^http:/, "ws:").replace(/^https:/, "wss:");
  return `${wsOrigin}/api/ws`;
}

export class WebCalibratorTransport implements CalibratorTransport {
  readonly kind = "web" as const;
  private readonly baseOrigin: string;
  private tokenPromise: Promise<string> | null = null;

  constructor(baseOrigin?: string) {
    this.baseOrigin = resolveBaseOrigin(baseOrigin);
  }

  private async ensureToken(): Promise<string> {
    if (!this.tokenPromise) {
      this.tokenPromise = (async () => {
        const res = await fetch(`${this.baseOrigin}/api/session`, {
          method: "POST",
          headers: {
            "X-Slime-Cal-Bootstrap": "1",
          },
        });
        if (!res.ok) {
          throw new Error(`Session handshake failed (HTTP ${res.status})`);
        }
        const data = (await res.json()) as { token?: string };
        if (!data.token) {
          throw new Error("Server returned an empty session token");
        }
        return data.token;
      })();
    }
    return this.tokenPromise;
  }

  private async requestJson<T>(
    path: string,
    init?: { method?: string; body?: unknown },
  ): Promise<T> {
    const token = await this.ensureToken();
    const headers: Record<string, string> = {
      "X-Slime-Cal-Token": token,
    };
    let bodyText: string | undefined;
    if (init?.body !== undefined) {
      headers["Content-Type"] = "application/json";
      bodyText = JSON.stringify(init.body);
    }

    const res = await fetch(`${this.baseOrigin}${path}`, {
      method: init?.method ?? "GET",
      headers,
      body: bodyText,
    });

    if (!res.ok) {
      let detail = `HTTP ${res.status}`;
      try {
        const payload = (await res.json()) as { error?: string };
        if (payload.error) detail = payload.error;
      } catch {
        detail = `HTTP ${res.status}`;
      }
      throw new Error(detail);
    }
    return (await res.json()) as T;
  }

  bootstrap(): Promise<BootstrapState> {
    return this.requestJson<BootstrapState>("/api/bootstrap");
  }

  scanDevices(): Promise<DeviceInventory> {
    return this.requestJson<DeviceInventory>("/api/devices");
  }

  async savePrinter(req: PrinterSaveRequest): Promise<PrinterView[]> {
    const data = await this.requestJson<{ printers: PrinterView[] }>("/api/printers", {
      method: "POST",
      body: req,
    });
    return data.printers;
  }

  async deletePrinter(selector: string): Promise<PrinterView[]> {
    const encoded = encodeURIComponent(selector);
    const data = await this.requestJson<{ printers: PrinterView[] }>(`/api/printers/${encoded}`, {
      method: "DELETE",
    });
    return data.printers;
  }

  async discoverLanPrinters(port = 8883): Promise<DiscoveredPrinter[]> {
    const data = await this.requestJson<{ printers: DiscoveredPrinter[] }>(
      "/api/printers/discover",
      {
        method: "POST",
        body: { port },
      },
    );
    return data.printers;
  }

  startRun(req: StartRunRequest): Promise<RunSnapshot> {
    return this.requestJson<RunSnapshot>("/api/run/start", {
      method: "POST",
      body: req,
    });
  }

  stopRun(): Promise<RunSnapshot> {
    return this.requestJson<RunSnapshot>("/api/run/stop", {
      method: "POST",
    });
  }

  async shutdown(): Promise<void> {
    // Web tab closing does not terminate the standalone loopback server.
  }

  subscribe(listener: (snapshot: RunSnapshot) => void): () => void {
    let disposed = false;
    let socket: WebSocket | null = null;
    let reconnectTimer: ReturnType<typeof setTimeout> | null = null;

    const connect = async () => {
      if (disposed) return;
      try {
        const token = await this.ensureToken();
        if (disposed) return;
        const ws = new WebSocket(resolveWsUrl(this.baseOrigin));
        socket = ws;
        ws.onopen = () => {
          if (disposed) {
            ws.close();
            return;
          }
          ws.send(JSON.stringify({ type: "auth", token }));
        };
        ws.onmessage = (event) => {
          if (disposed || typeof event.data !== "string") return;
          try {
            const frame = JSON.parse(event.data) as {
              type?: string;
              snapshot?: RunSnapshot;
            };
            if (frame.type === "snapshot" && frame.snapshot) {
              listener(frame.snapshot);
            }
          } catch {
            return;
          }
        };
        ws.onclose = () => {
          socket = null;
          if (!disposed) {
            reconnectTimer = setTimeout(() => {
              void connect();
            }, 1500);
          }
        };
        ws.onerror = () => {
          // Wait for onclose to schedule reconnect.
        };
      } catch {
        if (!disposed) {
          reconnectTimer = setTimeout(() => {
            void connect();
          }, 2000);
        }
      }
    };

    void connect();

    return () => {
      disposed = true;
      if (reconnectTimer !== null) {
        clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
      socket?.close();
      socket = null;
    };
  }
}
