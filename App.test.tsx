import { open, test } from "nsh/test";

test("renders desktop workbench, switches language and theme, navigates tabs and collapsible", async () => {
  const app = await open("./App.tsx", {
    width: 1220,
    height: 820,
    platform: "linux",
    locale: "zh-CN",
  });
  await app.waitFor("SlimeNRF 热床温漂校准台");
  await app.waitFor("Bambu 打印机");

  await app.press("id:lang-toggle-btn");
  await app.waitFor("SlimeNRF Bed Calibrator");
  await app.waitFor("Start Calibration");

  await app.press("id:theme-toggle-btn");
  await app.press("id:theme-toggle-btn");
  await app.press("id:theme-toggle-btn");

  await app.press("id:tab-profile");
  await app.waitFor("Control Mode");
  await app.press("id:mode-step-tab");
  await app.waitFor("Step Size");
  await app.press("id:mode-smooth-tab");
  await app.press("id:advanced-collapsible");
  await app.waitFor("Hold Band Tolerance");
  await app.press("id:csv-auto-btn");

  await app.press("id:tab-trackers");
  await app.waitFor("Per-Tracker Live Readings");

  await app.press("id:tab-monitor");
  await app.waitFor("Live Thermal Curve");
});

test("manages printer dialog, select dropdowns, and full simulated calibration with bed-off confirmation", async () => {
  const app = await open("./App.tsx", {
    width: 1220,
    height: 820,
    platform: "linux",
    locale: "zh-CN",
  });
  await app.waitFor("SlimeNRF 热床温漂校准台");
  await app.press("id:lang-toggle-btn");
  await app.waitFor("SlimeNRF Bed Calibrator");

  await app.press("id:manage-printers-btn");
  await app.waitFor("Manage Bambu Printers");
  await app.type("id:printer-id-input", "lab-a1");
  await app.type("id:printer-name-input", "Lab A1");
  await app.type("id:printer-host-input", "192.168.50.10");
  await app.type("id:printer-code-input", "87654321");
  await app.press("id:printer-dialog-save");
  await app.waitFor("Printer configuration saved");
  await app.press("id:printer-dialog-close");
  await app.waitFor("192.168.50.10:8883");

  await app.press("id:printer-select");
  await app.press("Lab A1 (192.168.50.10)");

  await app.press("id:simulation-switch");
  await app.waitFor("id:simulation-banner");

  await app.press("id:start-calibration-btn");
  await app.waitFor("Running");
  await app.press("id:stop-heat-btn");
  await app.waitFor("id:bed-off-confirmed-banner");

  await app.press("id:log-filter-events");
  await app.press("id:log-filter-warnings");
  await app.press("id:log-filter-all");
});

test("narrow viewport opens device rail inside Sheet drawer", async () => {
  const app = await open("./App.tsx", {
    width: 640,
    height: 800,
    platform: "linux",
    locale: "zh-CN",
  });
  await app.waitFor("SlimeNRF 热床温漂校准台");
  await app.press("id:open-devices-sheet");
  await app.waitFor("Bambu 打印机");
});
