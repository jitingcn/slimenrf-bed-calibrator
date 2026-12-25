# SlimeNRF Bed Calibrator Design System (NSH)

## 1. Atmosphere & Identity

A precision thermal workbench built on Native Shell (NSH 0.11.0). The workspace stays calm, restrained, and structured around real calibration decisions: ambient-compensated heating rate, accurate hold countdowns, live multi-series thermal curves, and unambiguous bed-off safety confirmation. Both light (warm porcelain) and dark (warm slate) appearances follow the same semantic token grammar.

## 2. Target Platforms

- **Desktop Native (Windows & Linux, macOS-compatible):** Custom themed hidden title bar (`titleBar()` insets preserved, drag region on chrome, safe close confirmation while heating), compact pointer controls (`32pt` default, `28pt` compact), keyboard shortcuts, and native in-process hardware access (`bedcal-native`).
- **Web (Loopback Browser):** Identical NSH UI packaged via `nsh package --target web`, served on `127.0.0.1` by `bedcal-server`, sharing desktop pointer ergonomics on wide viewports and moving the device rail into a left `Sheet` drawer on narrow viewports (`< 880pt`).

## 3. Semantic Theme Tokens (`theme.json`)

All presentation colors resolve exclusively through `theme.json` semantic tokens. Raw hex values exist only in `theme.json`.

- **Surfaces:** `background`, `sidebar`, `card`, `popover`, `muted`, `console`
- **Foregrounds:** `foreground`, `card-foreground`, `popover-foreground`, `muted-foreground`, `console-foreground`, `console-muted`
- **Actions & Focus:** `primary`, `primary-foreground`, `secondary`, `secondary-foreground`, `accent`, `accent-foreground`, `destructive`, `destructive-foreground`, `danger-text`, `ring`
- **Borders:** `border`, `input`
- **Thermal Status:** `info` / `info-soft` (discovering, active connection), `warning` / `warning-soft` (holding, paused RF, stopping), `success` / `success-soft` (bed off confirmed, completed), `danger-soft` / `destructive` (stop action, fault)
- **Chart Series:** `chart-1` (tracker mean + min-max spread band), `chart-2` (target trajectory), `chart-3` (bed actual temperature), `chart-4` (bed setpoint)

## 4. App-Owned `src/ui/` Layer

Feature code composes exclusively from `src/ui/` wrappers over `nsh/base` plus layout primitives (`View`, `Text`, `Scroll`, `List`) and `nsh/base/plot`:

- `Icon`: single 24pt Lucide SVG stroke family tinted by semantic tokens; no text glyph or emoji icons.
- `Button`, `IconButton`: variants (`primary`, `secondary`, `outline`, `ghost`, `danger`, `danger-soft`, `console`), sizes (`sm`, `md`, `lg`), loading spinner, press scale (`0.97`).
- `Input`, `NumberInput`, `Field`, `Select`, `Switch`, `Checkbox`, `Tabs` (`default` and `console` variants), `Collapsible`, `Progress`, `Badge`, `Card`, `SelectableCard`, `EmptyState`, `Separator`, `Dialog`, `AlertDialog`, `Sheet`, `Tooltip`, `ToastStack`, `Toast`.
- `UiGallery`: interactive review page exposing every variant and state in light and dark appearances.

## 5. Layout & Information Hierarchy

1. **Custom Desktop Title Bar (44pt):** Narrow-viewport Devices drawer button (`< 880pt`), brand mark, active status chip, elapsed timer, Theme toggle (System/Light/Dark), Language toggle (`中文 / EN`), and `Back to Workbench` button when UI Gallery is open via desktop menu (`Mod+Shift+G`).
2. **Left Device Rail (`w-72` / 288pt on wide viewports; left `Sheet` drawer on narrow viewports `< 880pt`):**
   - Active Printer selector (`Select`), connection summary, and `Manage / Scan…` button opening `PrinterDialog` with 1-click LAN discovery.
   - Receiver status card showing live HID receiver count, refresh button, auto-detected USB CDC serial port selector, `Test Printer` / `Check Trackers` diagnostic buttons, and active config file path.
3. **Main Calibration Workspace (desktop fixed viewport; narrow scrollable `<Scroll>` with `h-72` tab pane to prevent vertical chart compression):**
   - **Pinned Hero Status & Primary Control Bar:** Phase badge + live status message, `Simulation` switch with labeled simulated ambient room temperature (`°C`) and explicit `"Simulation — zero real heat"` banner, dominant `Start Calibration` button, persistent high-contrast `Stop & Turn Off Bed` danger button, 4-tile KPI readout (Tracker Mean/Min–Max, Actual vs Target Rate + signed ambient compensation, Bed Actual/Target, Hold Dwell Timer / ETA), and live `Progress` bar.
   - **Safety Confirmation & T-Cal Retry Strips:** Explicitly confirms whether `M104 S0` and `M140 S0` heat-off cleanup succeeded after stop or completion, and surfaces a one-click `Retry T-Cal Auto-Off` button if receiver serial ACK failed.
   - **Segmented Workspace Tabs (`Live Chart` / `Trackers (N)` / `Profile`):**
     - **Live Thermal Chart (`nsh/base/plot`):** Native multi-series linear-time curve with tracker min-max spread band, tracker mean, target trajectory, bed actual, stepped bed setpoint, keyboard focus ring, and interactive hover readout.
     - **Live Tracker Grid:** Per-tracker `SelectableCard` tiles with temperature, delta to target, RSSI, freshness indicator, magnetic-bed negative-temp warning banner, and pre-run inclusion toggles.
     - **Calibration Profile:** `Smooth Ramp` vs `Step & Hold` segmented tabs, inline core parameters (`Start`, `End`, `Ramp Rate`, `Final Hold`, `Bed Safety Cap`, plus `Step Size` / `Step Hold` in Step mode and `CSV Log Path` with `Auto Name` / desktop `Browse…`), and `Collapsible` advanced tuning (hold band tolerance, final per-tracker minimum, bed tracking tolerance, discovery/stale timers, tracker ID filter, final T-Cal auto-off, heat-off toggle).
   - **Bounded Virtualized Run Log (`List`):** Monospace console surface (`h-32 md:h-36 lg:h-44`) with dark-themed `console` filter tabs (`All` / `Events` / `Warnings / Errors`), `Copy`, and `Clear` actions.

## 6. Motion Inventory

Every state change on the workbench uses NSH native transitions, springs, or plot animations and honors `reduceMotion()`.

| State Change | Tool | Tokens | Reduced Motion |
| --- | --- | --- | --- |
| Button / icon button hover & press | CSS transition (`controlMotion`, `pressScale`) | `150ms ease-out`, scale `0.97` | Instant color, scale `1.0` |
| Busy spinner inside button | CSS spin animation | `motion-safe:animate-spin` | Static loader icon |
| Segmented tabs (`Smooth Ramp` / `Step & Hold`, log filters) | `nsh/base` `Tabs` native indicator | Sliding indicator, `150ms ease-out` | Instant jump |
| Switch track & thumb, Checkbox indicator | CSS transition (`controlMotion`) | `150ms ease-out`, thumb `translate-x-4` | Instant state swap |
| Select popup open/close | `popupStartingClass` / `popupEndingClass` | Enter `180ms ease-out` scale `0.95` + `-4pt`; Exit `120ms ease-in` | Instant show/hide |
| Narrow-viewport Device Rail drawer | `nsh/base` `Sheet` native edge slide | Edge slide + backdrop fade | Instant show/hide |
| Dialog open/close (`PrinterDialog`) | `nsh/base` `Dialog` animation | `fade` | `none` (instant) |
| Tooltip reveal/hide | `startingClass` / `endingClass` | `180ms` in, `100ms` out opacity | Instant |
| Toast notification enter/leave | `nsh/base` `Toast` transitions | Enter `180ms` `+8pt` fade; Exit `120ms` | Instant |
| Advanced parameters disclosure | `nsh/base` `Collapsible` `revealSpring` | `damping: 24, stiffness: 280` + chevron rotate `150ms` | Instant expand/collapse |
| Indeterminate progress bar (discovery/test) | `nsh/base` `Progress` pulse | `motion-safe:animate-pulse` | Static 1/3 indicator |
| Thermal chart crosshair & hover dots | `nsh/base/plot` `motion` (`enter`/`exit`/`pointer`) | Enter `150ms`, exit `120ms`, pointer `revealSpring` | `null` (instant jump) |
| Live numeric readouts (temp, rate, clock) | No motion (`tabular-nums`) | Deliberately static at 1 Hz to avoid jitter | Static |
| Language & theme switch | Immediate token swap | Zero animation, never interrupts active run | Immediate |

## 7. Accessibility & Keyboard Requirements

- All controls use `nsh/base` semantic roles (`button`, `switch`, `checkbox`, `tab`, `combobox`, `dialog`, `progressbar`) and visible `focus-visible:` rings.
- Escape never cancels an active hardware heating run; only an explicit Stop press or Stop-and-close confirmation interrupts hardware control.
- Complete Simplified Chinese (`zh-Hans`) and English (`en`) copy for all visible strings, switching live without stopping tasks.
