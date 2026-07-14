"use strict";

import { t, translateBackendMessage } from "./i18n.js";

const sessionToken = document.querySelector('meta[name="slime-cal-session"]').content;
let notificationTimer = null;

export const byId = (id) => document.getElementById(id);

export async function api(path, options = {}) {
  const headers = new Headers(options.headers || {});
  headers.set("X-Slime-Cal-Token", sessionToken);
  if (options.body) headers.set("Content-Type", "application/json");
  const response = await fetch(path, { ...options, headers });
  if (response.ok) return response.json();
  let message = `${response.status} ${response.statusText}`;
  try {
    const payload = await response.json();
    if (typeof payload.detail === "string") message = translateBackendMessage(payload.detail);
    if (Array.isArray(payload.detail)) {
      message = payload.detail.map((item) => translateBackendMessage(item.msg)).join("; ");
    }
  } catch {
    message = `${response.status} ${response.statusText}`;
  }
  throw new Error(message);
}

export function iconHref(name) {
  return `/static/icons.svg#${name}`;
}

export function setText(id, value) {
  byId(id).textContent = value;
}

export function setValue(id, value) {
  byId(id).value = value ?? "";
}

export function setChecked(id, checked) {
  byId(id).checked = Boolean(checked);
}

export function formatElapsed(seconds) {
  const total = Math.max(0, Math.floor(seconds));
  const minutes = Math.floor(total / 60);
  const remaining = total % 60;
  return `${String(minutes).padStart(2, "0")}:${String(remaining).padStart(2, "0")}`;
}

export function showNotification(message, tone = "success") {
  const notification = byId("notification");
  notification.dataset.tone = tone;
  notification.querySelector("span").textContent = message;
  notification.querySelector("use").setAttribute("href", iconHref(tone === "danger" ? "alert-triangle" : "check"));
  notification.setAttribute("role", tone === "danger" ? "alert" : "status");
  notification.hidden = false;
  if (notificationTimer) window.clearTimeout(notificationTimer);
  notificationTimer = window.setTimeout(hideNotification, 5000);
}

export function hideNotification() {
  const notification = byId("notification");
  if (notification.contains(document.activeElement)) document.activeElement.blur();
  notification.hidden = true;
}

function inputErrorElement(input) {
  const field = input.closest(".field");
  if (!field) return null;
  let error = field.querySelector(":scope > .input-error");
  if (!error) {
    error = document.createElement("span");
    error.id = `${input.id}-error`;
    error.className = "field-error input-error";
    error.setAttribute("aria-live", "polite");
    field.append(error);
  }
  input.setAttribute("aria-describedby", error.id);
  return error;
}

function constraintMessage(input) {
  if (input.validity.valueMissing) return t("validation.required");
  if (input.validity.rangeUnderflow) return t("validation.minimum", { value: input.min });
  if (input.validity.rangeOverflow) return t("validation.maximum", { value: input.max });
  if (input.validity.stepMismatch || input.validity.badInput) return t("validation.validNumber");
  return t("validation.validValue");
}

export function clearInputError(input) {
  input.removeAttribute("aria-invalid");
  const error = inputErrorElement(input);
  if (error) error.textContent = "";
}

export function validateForm(form, customErrors = new Map()) {
  let firstInvalid = null;
  for (const input of form.querySelectorAll("input, select")) {
    const customMessage = customErrors.get(input.id) || "";
    const message = customMessage || (input.checkValidity() ? "" : constraintMessage(input));
    const error = inputErrorElement(input);
    input.toggleAttribute("aria-invalid", Boolean(message));
    if (error) error.textContent = message;
    if (message && !firstInvalid) firstInvalid = input;
  }
  if (!firstInvalid) return true;
  firstInvalid.focus();
  return false;
}
