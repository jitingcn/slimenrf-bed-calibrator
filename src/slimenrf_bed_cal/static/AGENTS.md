# STATIC FRONTEND KNOWLEDGE

## ARCHITECTURE

Native HTML/CSS/ES modules. No framework, bundler, npm runtime, or client-side
template engine.

| File | Responsibility |
| --- | --- |
| `index.html` | Stable DOM IDs, semantic structure, ARIA, i18n markers, session meta placeholder |
| `app.js` | Single page-state owner, event wiring, payloads, polling, orchestration |
| `dom.js` | Authenticated API helper, safe DOM writes, notifications, inline validation |
| `printer_view.js` | Printer selection and configuration-form rendering |
| `run_view.js` | Run-state presentation, progress, logs, busy/stop control state |
| `i18n.js` | Chinese/English catalogs, document translation, backend-message adapters |
| `styles.css` | `../../../DESIGN.md` tokens, layout, states, responsive and reduced-motion rules |

## DOM AND STATE CONTRACTS

- Treat element IDs and `data-i18n*` attributes as module interfaces; update all
  consumers together.
- Keep mutable page state in `app.js`; render printers through `printer_view.js`
  and run state through `run_view.js`.
- Preserve `idle`, `running`, `stopping`, `succeeded`, `failed`, and `cancelled`.
- While busy, disable conflicting device/config actions; keep Stop enabled until
  cleanup reaches a terminal state.
- Preserve log offset, near-bottom autoscroll, polling re-entry guard, and one
  terminal notification per requested task.
- Build untrusted content with `textContent`, DOM constructors, and `new Option`.
  Never render backend, config, printer, or log data as HTML strings.

## I18N CONTRACT

- Keep `zh-CN` and `en` catalogs key-for-key complete.
- Localize visible controls, validation, notifications, ARIA names, titles,
  placeholders, run states, and dynamic printer labels.
- A language change updates `<html lang>` and re-renders current dynamic state;
  it must not restart or interrupt hardware work.
- Backend translation is an explicit compatibility adapter. Update exact,
  prefix, or regex mappings when backend wording changes.
- Leave raw hardware log lines unchanged so copied diagnostic evidence is exact.

## SECURITY CONTRACT

- Route every API request through `dom.js::api()` so it carries
  `X-Slime-Cal-Token` from the server-replaced meta placeholder.
- Never persist, log, render, or copy the session token or printer access code.
- Stored credentials are represented only by `has_access_code`; blank edits keep
  the existing credential.
- Keep scripts, styles, icons, and requests same-origin. Inline code or external
  assets require coordinated CSP changes in `../gui_app.py` and security tests.
- Check frontend security changes with `../gui.py`, `../gui_app.py`, and
  `../../../tests/test_gui_app.py`; loopback binding and no-store are load-bearing.

## DESIGN AND ACCESSIBILITY

- `../../../DESIGN.md` is binding. Use declared color, spacing, type, radius,
  depth, and motion tokens; update the contract before adding a new token/state.
- Preserve landmarks, skip link, visible labels, inline `aria-describedby`
  errors, named icon buttons, text-plus-color status, focus rings, and targets.
- Keep progress and logs screen-reader meaningful; do not move focus for routine
  status updates.
- Preserve usable layouts at 320px and 200% zoom, plus the 980/760/460px
  transitions and `prefers-reduced-motion` behavior.

## PRECISE VERIFICATION

- Run `node --check` on every changed `.js` module.
- From repository root, run `uv run pytest -q tests/test_gui_app.py`.
- For i18n changes, prove catalog parity and exercise static/dynamic text in both
  languages.
- For UI changes, use real Chromium at 320/375/768/1280px in both languages;
  exercise validation, disclosure, password reveal, notifications, log scroll,
  keyboard order, 200% zoom, reduced motion, and every run state.
- Do not claim visual QA from source inspection alone. Retain screenshots and
  report console, page, and request failures.
