import { Text, View } from "nsh";
import { isAvailable as isDesktopAvailable, titleBar } from "nsh/desktop";

import {
  cycleThemePreference,
  showDeviceSheet,
  showGallery,
  snapshot,
  themePreference,
} from "../store/appStore";
import { formatDuration, toggleLocale, tr } from "../store/i18n";
import { Badge, Button, Icon, IconButton, Tooltip, type BadgeTone, type IconName } from "../ui";

function statusTone(): BadgeTone {
  const status = snapshot().status;
  if (status === "running") return "info";
  if (status === "stopping") return "warning";
  if (status === "succeeded") return "success";
  if (status === "failed") return "danger";
  return "neutral";
}

function statusIcon(): IconName {
  const status = snapshot().status;
  if (status === "running") return "activity";
  if (status === "stopping") return "pause";
  if (status === "succeeded") return "check-circle";
  if (status === "failed") return "alert-circle";
  return "thermometer";
}

function themeIcon(): IconName {
  const pref = themePreference();
  if (pref === "light") return "sun";
  if (pref === "dark") return "moon";
  return "monitor";
}

function themeLabel(): string {
  const pref = themePreference();
  if (pref === "light") return tr("app.theme.light");
  if (pref === "dark") return tr("app.theme.dark");
  return tr("app.theme.system");
}

export function TitleBar(props: { narrow: boolean }) {
  const barInsets = () => (isDesktopAvailable ? titleBar() : { height: 44, left: 0, right: 0 });
  const barHeight = () => Math.max(44, barInsets().height || 44);

  return (
    <View
      desktop={{ windowDrag: true }}
      class="shrink-0 flex-row items-center justify-between gap-2 border-b border-border bg-sidebar"
      style={{
        height: barHeight(),
        paddingLeft: barInsets().left + 12,
        paddingRight: barInsets().right + 12,
      }}
    >
      <View class="min-w-0 flex-1 flex-row items-center gap-2.5">
        <If when={props.narrow && !showGallery()}>
          <View desktop={{ windowDrag: false }}>
            <IconButton
              testID="open-devices-sheet"
              icon="menu"
              size="sm"
              variant="ghost"
              accessibilityLabel={tr("app.devices")}
              onPress={() => showDeviceSheet.set(true)}
            />
          </View>
        </If>

        <View class="size-7 shrink-0 items-center justify-center rounded-(--radius) bg-primary/15">
          <Icon name="flame" size={15} tone="primary" />
        </View>

        <Text
          style={{ numberOfLines: 1 }}
          class="min-w-0 shrink truncate text-(length:--type-sm) font-semibold text-foreground"
        >
          {tr("app.title")}
        </Text>

        <Badge
          testID="status-badge"
          label={tr(`status.${snapshot().status}`)}
          tone={statusTone()}
          icon={statusIcon()}
        />

        <If when={snapshot().elapsedSeconds > 0}>
          <View class="hidden flex-row items-center gap-1 md:flex">
            <Icon name="clock" size={13} tone="muted-foreground" />
            <Text class="font-mono text-(length:--type-xs) text-muted-foreground tabular-nums">
              {formatDuration(snapshot().elapsedSeconds)}
            </Text>
          </View>
        </If>
      </View>

      <View desktop={{ windowDrag: false }} class="shrink-0 flex-row items-center gap-1.5">
        <If when={showGallery()}>
          <Button
            testID="back-workbench-btn"
            size="sm"
            variant="secondary"
            icon="sliders"
            label={tr("app.backToWorkbench")}
            onPress={() => showGallery.set(false)}
          />
        </If>

        <IconButton
          testID="theme-toggle-btn"
          icon={themeIcon()}
          size="sm"
          variant="ghost"
          accessibilityLabel={themeLabel()}
          tooltip={<Tooltip label={themeLabel()} />}
          onPress={cycleThemePreference}
        />

        <Button
          testID="lang-toggle-btn"
          size="sm"
          variant="outline"
          icon="globe"
          label={tr("app.lang.switch")}
          accessibilityLabel={tr("app.lang.label")}
          tooltip={<Tooltip label={tr("app.lang.label")} />}
          onPress={toggleLocale}
        />
      </View>
    </View>
  );
}
