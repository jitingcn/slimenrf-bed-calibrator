"use strict";

import { byId, formatElapsed, setText, showNotification } from "./dom.js";
import { t, translateBackendMessage } from "./i18n.js";

export function isBusy(state) {
  return state.run?.status === "running" || state.run?.status === "stopping";
}

function runPresentation(status) {
  const presentations = {
    idle: [t("run.idle"), "idle"],
    running: [t("run.running"), "info"],
    stopping: [t("run.stopping"), "warning"],
    succeeded: [t("run.succeeded"), "success"],
    failed: [t("run.failed"), "danger"],
    cancelled: [t("run.cancelled"), "warning"],
  };
  return presentations[status] || [status, "idle"];
}

function stageLabel(snapshot) {
  if (snapshot.current_target_c != null) return `${snapshot.current_target_c} °C`;
  if (snapshot.status === "failed") return t("stage.failed");
  if (snapshot.status === "succeeded") return t("stage.succeeded");
  if (snapshot.status === "cancelled") return t("stage.cancelled");
  if (snapshot.action === "printer-status") return t("stage.printerStatus");
  if (snapshot.action === "read-temp") return t("stage.readTemp");
  if (snapshot.action === "calibrate") return t("stage.calibrate");
  return t("task.waiting");
}

function progressValue(snapshot) {
  if (snapshot.status === "succeeded") return 100;
  if (snapshot.current_target_c == null || snapshot.end_target_c == null) return null;
  const start = Number(byId("start-temp").value);
  const span = Math.max(1, snapshot.end_target_c - start);
  return Math.max(0, Math.min(100, ((snapshot.current_target_c - start) / span) * 100));
}

function setBusyState(state, hasSelectedPrinter) {
  const busy = isBusy(state);
  const selectors = [
    "#printer-select", "#refresh-printers", "#new-printer", "#printer-form input", "#printer-form button",
    "#test-printer", "#test-receiver", "#calibration-form input", "#start-calibration", "#dry-run",
  ];
  document.querySelectorAll(selectors.join(",")).forEach((element) => {
    element.disabled = busy;
  });
  document.querySelectorAll("details").forEach((details) => {
    details.dataset.disabled = String(busy);
  });
  byId("stop-run").disabled = !busy;
  byId("delete-printer").disabled = busy || !hasSelectedPrinter;
}

export function renderRun(snapshot, state, hasSelectedPrinter) {
  const wasStatus = state.run?.status || state.previousStatus;
  state.previousStatus = wasStatus;
  state.run = snapshot;
  const [label, tone] = runPresentation(snapshot.status);
  for (const id of ["run-state", "header-status"]) {
    const chip = byId(id);
    chip.dataset.tone = tone;
    chip.querySelector("span").textContent = label;
  }
  setText("stage-value", stageLabel(snapshot));
  const localizedMessage = translateBackendMessage(snapshot.message);
  setText("run-message", localizedMessage);
  setText("elapsed", formatElapsed(snapshot.elapsed_seconds));

  const progress = progressValue(snapshot);
  const track = byId("progress-track");
  const runningWithoutValue = snapshot.status === "running" && progress == null;
  track.dataset.indeterminate = String(runningWithoutValue);
  const numericProgress = progress ?? 0;
  track.setAttribute("aria-valuenow", String(Math.round(numericProgress)));
  byId("progress-fill").style.transform = runningWithoutValue ? "" : `scaleX(${numericProgress / 100})`;

  const log = byId("run-log");
  const nearBottom = log.scrollHeight - log.scrollTop - log.clientHeight < 48;
  const visibleLogs = snapshot.logs.slice(state.logOffset);
  log.textContent = visibleLogs.length ? visibleLogs.join("\n") : t("log.waiting");
  if (nearBottom) log.scrollTop = log.scrollHeight;

  setBusyState(state, hasSelectedPrinter);
  const completedNow = state.taskRequested || ["running", "stopping"].includes(wasStatus);
  if (completedNow && ["succeeded", "failed", "cancelled"].includes(snapshot.status)) {
    const noticeTone = snapshot.status === "failed" ? "danger" : "success";
    showNotification(localizedMessage, noticeTone);
    state.taskRequested = false;
  }
  state.previousStatus = snapshot.status;
}
