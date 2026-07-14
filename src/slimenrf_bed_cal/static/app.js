"use strict";

import {
  api,
  byId,
  clearInputError,
  hideNotification,
  iconHref,
  setText,
  showNotification,
  validateForm,
} from "./dom.js";
import { initI18n, t, translateBackendMessage } from "./i18n.js";
import {
  applyDefaults as applyDefaultsView,
  clearPrinterForm,
  fillPrinterForm as fillPrinterFormView,
  renderPrinters as renderPrintersView,
  selectedPrinter as selectedPrinterView,
} from "./printer_view.js";
import { renderRun as renderRunView } from "./run_view.js";

const state = {
  printers: [],
  run: null,
  previousStatus: null,
  defaultsApplied: false,
  logOffset: 0,
  polling: false,
  taskRequested: false,
};

const selectedPrinter = () => selectedPrinterView(state);
const renderPrinters = (preferredSelector = null, updateForm = true) =>
  renderPrintersView(state, preferredSelector, updateForm);
const fillPrinterForm = () => fillPrinterFormView(state);
const applyDefaults = (defaults) => applyDefaultsView(state, defaults);
const renderRun = (snapshot) => renderRunView(snapshot, state, Boolean(selectedPrinter()));

async function loadBootstrap() {
  const bootstrap = await api("/api/bootstrap");
  state.printers = bootstrap.printers;
  applyDefaults(bootstrap.defaults);
  renderPrinters();
  setText("config-path", bootstrap.config_path);
  byId("config-path").title = bootstrap.config_path;
  renderRun(bootstrap.run);
}

function printerPayload() {
  const existingSelector = byId("existing-selector").value.trim() || null;
  const accessCode = byId("printer-access-code").value.trim();
  const current = selectedPrinter();
  if (!accessCode && !current?.has_access_code && !existingSelector) {
    throw new Error(t("validation.accessCode"));
  }
  return {
    existing_selector: existingSelector,
    id: byId("printer-id").value.trim() || null,
    name: byId("printer-name").value.trim() || null,
    host: byId("printer-host").value.trim() || null,
    access_code: accessCode || null,
    port: Number(byId("printer-port").value),
    verify_tls: byId("verify-tls").checked,
    tls_fingerprint: byId("tls-fingerprint").value.trim() || null,
  };
}

function calibrationPayload() {
  return {
    start_temp: Number(byId("start-temp").value),
    end_temp: Number(byId("end-temp").value),
    hold_seconds: Number(byId("hold-seconds").value),
    tolerance_c: Number(byId("tolerance-c").value),
    tracker_ids: byId("tracker-ids").value.trim() || "all",
    csv_path: byId("csv-path").value.trim(),
    discover_seconds: Number(byId("discover-seconds").value),
    final_tcal_auto_off: byId("final-tcal-auto-off").checked,
    final_tracker_min_c: Number(byId("final-tracker-min-c").value),
    final_hold_seconds: Number(byId("final-hold-seconds").value),
    receiver_serial_port: byId("receiver-serial-port").value.trim(),
    adaptive_bed: byId("adaptive-bed").checked,
  };
}

function validateCalibration() {
  const form = byId("calibration-form");
  const start = Number(byId("start-temp").value);
  const end = Number(byId("end-temp").value);
  const customErrors = new Map();
  if (start > end) customErrors.set("end-temp", t("validation.endBeforeStart"));
  if (!validateForm(form, customErrors)) throw new Error(t("validation.checkCalibration"));
}

async function startAction(action) {
  const selector = byId("printer-select").value || null;
  const payload = {
    action,
    printer_selector: selector,
    dry_run: byId("dry-run").checked,
  };
  if (action === "calibrate") {
    validateCalibration();
    payload.calibration = calibrationPayload();
  }
  if (action === "read-temp") payload.read_seconds = 10;
  hideNotification();
  state.logOffset = 0;
  state.taskRequested = true;
  try {
    const snapshot = await api("/api/run/start", { method: "POST", body: JSON.stringify(payload) });
    renderRun(snapshot);
  } catch (error) {
    state.taskRequested = false;
    throw error;
  }
}

async function pollRun() {
  if (state.polling) return;
  state.polling = true;
  try {
    renderRun(await api("/api/run"));
  } catch (error) {
    showNotification(error.message, "danger");
  } finally {
    state.polling = false;
  }
}

byId("printer-select").addEventListener("change", fillPrinterForm);
byId("new-printer").addEventListener("click", clearPrinterForm);
byId("refresh-printers").addEventListener("click", async () => {
  try {
    await loadBootstrap();
    showNotification(t("notice.refreshed"));
  } catch (error) {
    showNotification(error.message, "danger");
  }
});

byId("printer-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  event.currentTarget.classList.add("was-validated");
  setText("printer-form-error", "");
  if (!validateForm(event.currentTarget)) {
    setText("printer-form-error", t("validation.checkDevice"));
    return;
  }
  try {
    const payload = printerPayload();
    state.printers = await api("/api/printers", { method: "POST", body: JSON.stringify(payload) });
    const preferred = payload.id || payload.name;
    renderPrinters(preferred);
    showNotification(t("notice.saved"));
  } catch (error) {
    setText("printer-form-error", error.message);
    showNotification(error.message, "danger");
  }
});

byId("delete-printer").addEventListener("click", async () => {
  const printer = selectedPrinter();
  if (!printer || !window.confirm(t("notice.confirmDelete", { name: printer.name || printer.id || printer.selector }))) {
    return;
  }
  try {
    state.printers = await api("/api/printers/delete", {
      method: "POST",
      body: JSON.stringify({ selector: printer.selector }),
    });
    renderPrinters();
    showNotification(t("notice.deleted"));
  } catch (error) {
    showNotification(error.message, "danger");
  }
});

function updateAccessCodeToggle() {
  const input = byId("printer-access-code");
  const reveal = input.type === "password";
  const key = reveal ? "device.showAccessCode" : "device.hideAccessCode";
  const button = byId("toggle-access-code");
  button.dataset.i18nAriaLabel = key;
  button.dataset.i18nTitle = key;
  button.setAttribute("aria-label", t(key));
  button.title = t(key);
}

byId("toggle-access-code").addEventListener("click", () => {
  const input = byId("printer-access-code");
  const reveal = input.type === "password";
  input.type = reveal ? "text" : "password";
  byId("toggle-access-code").querySelector("use").setAttribute("href", iconHref(reveal ? "eye-off" : "eye"));
  updateAccessCodeToggle();
});

byId("test-printer").addEventListener("click", async () => {
  try {
    await startAction("printer-status");
  } catch (error) {
    showNotification(error.message, "danger");
  }
});

byId("test-receiver").addEventListener("click", async () => {
  try {
    await startAction("read-temp");
  } catch (error) {
    showNotification(error.message, "danger");
  }
});

byId("calibration-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  event.currentTarget.classList.add("was-validated");
  setText("calibration-form-error", "");
  try {
    await startAction("calibrate");
  } catch (error) {
    setText("calibration-form-error", error.message);
    showNotification(error.message, "danger");
  }
});

document.querySelectorAll("#printer-form input, #calibration-form input").forEach((input) => {
  input.addEventListener("input", () => {
    clearInputError(input);
    if (input.closest("#printer-form")) setText("printer-form-error", "");
    if (input.closest("#calibration-form")) setText("calibration-form-error", "");
    if (["start-temp", "end-temp"].includes(input.id)) {
      clearInputError(byId("start-temp"));
      clearInputError(byId("end-temp"));
    }
  });
});

byId("stop-run").addEventListener("click", async () => {
  try {
    renderRun(await api("/api/run/stop", { method: "POST" }));
  } catch (error) {
    showNotification(error.message, "danger");
  }
});

byId("copy-log").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(byId("run-log").textContent);
    showNotification(t("notice.logCopied"));
  } catch {
    showNotification(t("notice.clipboardFailed"), "danger");
  }
});

byId("clear-log").addEventListener("click", () => {
  state.logOffset = state.run?.logs.length || 0;
  byId("run-log").textContent = t("log.waitingNew");
});

byId("notification").querySelector("button").addEventListener("click", () => {
  hideNotification();
});

document.querySelectorAll("details").forEach((details) => {
  details.querySelector("summary").addEventListener("click", (event) => {
    if (details.dataset.disabled === "true") event.preventDefault();
  });
});

window.addEventListener("languagechange", () => {
  renderPrinters(null, false);
  if (state.run) renderRun(state.run);
  updateAccessCodeToggle();
  document
    .querySelectorAll(".input-error, #printer-form-error, #calibration-form-error, #notification > span")
    .forEach((element) => {
      if (element.textContent) element.textContent = translateBackendMessage(element.textContent);
    });
});

initI18n();
updateAccessCodeToggle();
loadBootstrap().catch((error) => showNotification(error.message, "danger"));
window.setInterval(pollRun, 750);
