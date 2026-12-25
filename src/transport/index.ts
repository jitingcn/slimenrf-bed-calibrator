import { platform } from "nsh";

import { NativeCalibratorTransport } from "./native";
import type { CalibratorTransport } from "./types";
import { WebCalibratorTransport } from "./web";

export * from "./types";

let activeTransport: CalibratorTransport | null = null;

export function getTransport(): CalibratorTransport {
  if (!activeTransport) {
    activeTransport =
      platform.os === "web"
        ? new WebCalibratorTransport()
        : new NativeCalibratorTransport();
  }
  return activeTransport;
}

