# SlimeNRF Bed Calibrator Design System

## 1. Atmosphere & Identity

A quiet workbench instrument: precise enough for a technical operator, calm enough for a first-time user. The signature is the warm calibration rail, a narrow vertical temperature track that changes from cool teal through amber to coral while the surrounding interface remains neutral and work-focused. The live log is the only dark surface, making machine output feel contained and inspectable.

## 2. Color

### Palette

| Role | Token | Value | Usage |
| --- | --- | --- | --- |
| Canvas | `--surface-canvas` | `#F4F5F2` | Page background |
| Primary surface | `--surface-primary` | `#FFFFFF` | Main workspace and inputs |
| Secondary surface | `--surface-secondary` | `#ECEEEA` | Sidebar and grouped controls |
| Elevated surface | `--surface-elevated` | `#FFFFFF` | Popovers and notifications |
| Log surface | `--surface-log` | `#171A1B` | Live hardware log |
| Primary text | `--text-primary` | `#181B1A` | Headings and values |
| Secondary text | `--text-secondary` | `#52605A` | Labels and metadata |
| Muted text | `--text-muted` | `#75817B` | Optional hints and disabled text |
| Inverse text | `--text-inverse` | `#F3F5F2` | Text on dark surfaces |
| Border | `--border-default` | `#D5DAD5` | Inputs and region separators |
| Strong border | `--border-strong` | `#AAB3AD` | Hover and selected states |
| Focus | `--focus-ring` | `#167D86` | Keyboard focus |
| Primary action | `--action-primary` | `#176F64` | Start and save actions |
| Primary hover | `--action-primary-hover` | `#125B53` | Primary hover |
| Cool status | `--status-info` | `#167D86` | Discovery and active connection |
| Warm status | `--status-warning` | `#A96608` | Attention and stopping |
| Hot status | `--status-danger` | `#B8473D` | Stop and failures |
| Success | `--status-success` | `#2E7546` | Connected and completed |
| Disabled | `--state-disabled` | `#B8BFBA` | Disabled controls |
| Info tint | `--info-soft` | `#E2F0F0` | Informational status chip background |
| Warning tint | `--warning-soft` | `#F6EAD3` | Waiting and stopping background |
| Danger tint | `--danger-soft` | `#F7E5E2` | Error and destructive hover background |
| Success tint | `--success-soft` | `#E4F0E7` | Completed status background |
| Log muted | `--log-muted` | `#9EAAA4` | Secondary controls on the log surface |

### Rules

- Color follows the thermal story: teal means discovery or active work, amber means waiting, coral means stop or error, and green means success.
- Status always includes text and, where space permits, an icon. Color never carries meaning alone.
- The log is the only large dark surface. The application must not become a one-hue dark dashboard.
- Raw color values exist only in this document and the token declaration in the shared stylesheet.

## 3. Typography

### Scale

| Level | Size | Weight | Line height | Usage |
| --- | --- | --- | --- | --- |
| Page title | 24px | 650 | 1.25 | Product name |
| Workspace value | 32px | 650 | 1.15 | Current stage or temperature |
| Section heading | 18px | 650 | 1.35 | Major regions |
| Control heading | 16px | 600 | 1.4 | Form groups |
| Body | 16px | 400 | 1.55 | Default content and inputs |
| Label | 14px | 600 | 1.4 | Field labels and buttons |
| Caption | 13px | 500 | 1.45 | Status and metadata |
| Log | 13px | 450 | 1.55 | Machine output |

### Font Stacks

- UI: `"Segoe UI", "Noto Sans SC", "PingFang SC", "Microsoft YaHei", system-ui, sans-serif`
- Log: `"Cascadia Mono", "SFMono-Regular", Consolas, "Liberation Mono", monospace`

### Rules

- Letter spacing is `0` at every level.
- Numeric status uses tabular figures to prevent movement while values update.
- Body text never falls below 13px; interactive labels and fields remain at least 14px.

## 4. Spacing & Layout

### Base Unit

All spacing derives from 4px.

| Token | Value | Usage |
| --- | --- | --- |
| `--space-1` | 4px | Tight icon alignment |
| `--space-2` | 8px | Inline controls |
| `--space-3` | 12px | Field groups |
| `--space-4` | 16px | Standard region padding |
| `--space-5` | 20px | Compact section separation |
| `--space-6` | 24px | Main region padding |
| `--space-8` | 32px | Major group separation |
| `--space-10` | 40px | Wide workspace gutter |

### Grid

- Desktop: 320px setup rail plus a flexible workspace, with a 1px separator and no floating page card.
- Tablet: 280px setup rail plus workspace.
- Mobile below 760px: setup and workspace stack; the primary run controls remain before the log.
- Maximum content width is 1440px, but the application fills smaller viewports.
- Fixed-format controls use stable heights: 44px inputs/buttons, 40px compact buttons, and a minimum 240px log viewport.

## 5. Components

### App Shell

- **Structure**: skip link, header, setup rail, main workspace, notification region.
- **States**: ready, running, stopping, completed, failed, disconnected.
- **Accessibility**: landmarks and one `h1`; main content is directly reachable from the skip link.
- **Responsive**: two columns on desktop and one column on mobile without horizontal scrolling.

### Device Selector

- **Structure**: labeled select, refresh icon button, add/edit action, connection status.
- **States**: empty, selected, discovering, connected, error, disabled while a hardware task runs.
- **Accessibility**: visible label, status in `aria-live`, icon buttons have names and tooltips.

### Labeled Field

- **Variants**: text, password with reveal control, number, file path, checkbox, select.
- **States**: default, hover, focus, invalid, disabled, read-only.
- **Spacing**: `--space-2` between label and control; `--space-1` before field error.
- **Accessibility**: every input has a persistent label; errors use `aria-describedby` and `role="alert"`.

### Command Button

- **Variants**: primary, secondary, quiet icon, danger.
- **States**: default, hover, active, focus, disabled, loading.
- **Geometry**: 6px radius, stable 44px target, icon at 18px.
- **Motion**: color and opacity transition over `--motion-micro`; no layout-changing animation.

### Status Chip

- **Variants**: idle, info, warning, success, danger.
- **Structure**: 8px status mark plus concise text; 6px radius, not a full pill.
- **Accessibility**: status text is always present and updates through `aria-live` only when meaningful.

### Progress Track

- **Structure**: action title, elapsed time, current stage value, range track, textual state.
- **States**: idle, indeterminate, running, stopping, complete, failed, cancelled.
- **Motion**: progress uses transform-only movement; indeterminate motion is disabled under reduced motion.
- **Accessibility**: native progress semantics with textual fallback.

### Log Viewport

- **Structure**: toolbar, copy/clear icon actions, preformatted output.
- **States**: empty, streaming, error content, paused at completion.
- **Accessibility**: `role="log"`, polite live updates, keyboard scrolling, copied confirmation outside the viewport.
- **Content**: serials remain masked by the domain layer; access codes are never rendered.

### Details Disclosure

- **Structure**: native `details` and `summary`, followed by advanced calibration fields.
- **States**: collapsed, expanded, disabled during a run.
- **Accessibility**: native keyboard and expanded-state behavior.

### Notification

- **Variants**: success, warning, error.
- **States**: entering, visible, dismissed.
- **Accessibility**: success uses `status`; errors use `alert`; focus moves only for blocking form errors.

### Language Toggle

- **Structure**: one compact header button showing the language available after activation (`EN` or `中文`).
- **States**: Chinese active and English active; the selection persists locally and re-renders the current task without restarting it.
- **Geometry**: the standard 40px compact-control height with a minimum 40px width.
- **Accessibility**: the visible target language is reinforced by a localized `aria-label` and `title`; changing language updates the document `lang` attribute.

## 6. Motion & Interaction

| Token | Duration | Easing | Usage |
| --- | --- | --- | --- |
| `--motion-micro` | 120ms | ease-out | Button and input feedback |
| `--motion-standard` | 200ms | ease-in-out | Disclosure and notification |
| `--motion-progress` | 400ms | ease-out | Progress position updates |

- Motion communicates task state only. There is no decorative entrance animation.
- Only `transform`, `opacity`, `color`, `background-color`, and `border-color` transition.
- `prefers-reduced-motion: reduce` removes indeterminate movement and shortens transitions to zero.
- Starting a task disables conflicting controls immediately. Stopping remains available until cleanup finishes.
- Language changes are immediate and do not animate or interrupt a hardware task.

## 7. Depth & Surface

The strategy is mixed tonal shift plus restrained borders.

- Canvas, setup rail, workspace, and log are separated by tonal contrast.
- Inputs and compact control groups use 1px borders.
- Floating notifications use one shadow: `0 8px 24px rgba(24, 27, 26, 0.12)`.
- The notification shadow is exposed as `--shadow-notification`; components do not repeat its color.
- Cards are reserved for repeated device choices and notifications. Page sections remain unframed.
- Border radius is 8px or less.

## 8. Accessibility Constraints & Accepted Debt

### Constraints

- Target WCAG 2.2 AA: 4.5:1 body contrast, 3:1 large text and controls, and visible 2px focus on every interactive element.
- All workflows are keyboard reachable in DOM order; Escape never silently abandons a running hardware task.
- Controls have at least a 44px target, except compact toolbar icons whose clickable box remains 40px with 8px separation.
- Errors name the cause and next recovery action. Running, stopping, success, and failure are announced without replacing the user's current focus.
- Every operator-facing label, control name, validation message, notification, and task state has complete Simplified Chinese and English text. Raw hardware diagnostic log lines remain unmodified so copied evidence stays exact.
- The mobile layout supports 320px width and 200% browser zoom without horizontal scrolling.

### Inclusive Personas

- First-time maker: needs defaults, plain labels, and one dominant next action.
- Experienced operator: needs fast device switching, advanced settings, and full logs.
- Keyboard or low-vision user: needs stable focus order, strong focus treatment, zoom-safe layout, and text-plus-color state.
- Distracted operator near hardware: needs unambiguous stop behavior and confirmation that heat was turned off.

### Accepted Debt

| Item | Location | Why accepted | Owner / Exit |
| --- | --- | --- | --- |
| No dark application theme | Entire GUI | The local hardware tool prioritizes one verified high-contrast theme; the log already provides a low-glare output surface. | Add only after both themes can be hardware-flow tested. |
| Live temperature chart deferred | Workspace | The existing domain layer emits Rich output rather than structured telemetry; parsing logs would be brittle. | Add after a typed calibration event sink exists. |
