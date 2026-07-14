"use strict";

import { byId, setChecked, setText, setValue } from "./dom.js";
import { t } from "./i18n.js";
import { isBusy } from "./run_view.js";

export function selectedPrinter(state) {
  const selector = byId("printer-select").value;
  return state.printers.find((printer) => printer.selector === selector) || null;
}

export function renderPrinters(state, preferredSelector = null, updateForm = true) {
  const select = byId("printer-select");
  const previous = preferredSelector || select.value;
  select.replaceChildren();
  if (state.printers.length === 0) {
    select.add(new Option(t("device.unconfigured"), ""));
  } else {
    for (const printer of state.printers) {
      const label = printer.name || printer.id || printer.selector;
      const location = printer.host || t("device.autoDiscover");
      select.add(new Option(`${label} · ${location}`, printer.selector));
    }
  }
  const selectable = state.printers.some((printer) => printer.selector === previous);
  select.value = updateForm ? (selectable ? previous : state.printers[0]?.selector || "") : previous;
  if (updateForm) {
    fillPrinterForm(state);
  } else {
    const printer = selectedPrinter(state);
    byId("printer-access-code").placeholder = printer?.has_access_code ? t("device.saved") : "";
  }
}

export function fillPrinterForm(state) {
  const printer = selectedPrinter(state);
  setValue("existing-selector", printer?.selector);
  setValue("printer-name", printer?.name);
  setValue("printer-id", printer?.id);
  setValue("printer-host", printer?.host);
  setValue("printer-port", printer?.port || 8883);
  setValue("tls-fingerprint", printer?.tls_fingerprint);
  setChecked("verify-tls", printer?.verify_tls);
  setValue("printer-access-code", "");
  byId("printer-access-code").placeholder = printer?.has_access_code ? t("device.saved") : "";
  byId("delete-printer").disabled = !printer || isBusy(state);
  setText("printer-form-error", "");
}

export function clearPrinterForm() {
  byId("printer-form").classList.remove("was-validated");
  byId("printer-select").value = "";
  setValue("existing-selector", "");
  setValue("printer-name", "");
  setValue("printer-id", "");
  setValue("printer-host", "");
  setValue("printer-port", 8883);
  setValue("tls-fingerprint", "");
  setValue("printer-access-code", "");
  setChecked("verify-tls", false);
  byId("printer-access-code").placeholder = "";
  byId("delete-printer").disabled = true;
  byId("printer-name").focus();
}

export function applyDefaults(state, defaults) {
  if (state.defaultsApplied) return;
  const entries = [
    ["start-temp", defaults.start_temp],
    ["end-temp", defaults.end_temp],
    ["hold-seconds", defaults.hold_seconds],
    ["tolerance-c", defaults.tolerance_c],
    ["tracker-ids", defaults.tracker_ids],
    ["csv-path", defaults.csv_path],
    ["discover-seconds", defaults.discover_seconds],
    ["final-tracker-min-c", defaults.final_tracker_min_c],
    ["final-hold-seconds", defaults.final_hold_seconds],
    ["receiver-serial-port", defaults.receiver_serial_port],
  ];
  for (const [id, value] of entries) setValue(id, value);
  setChecked("adaptive-bed", defaults.adaptive_bed);
  setChecked("final-tcal-auto-off", defaults.final_tcal_auto_off);
  state.defaultsApplied = true;
}
