import { Scroll, Text, View } from "nsh";

import { DeviceRail } from "../components/DeviceRail";
import { LogConsole } from "../components/LogConsole";
import { ProfileConfig } from "../components/ProfileConfig";
import { ThermalChart } from "../components/ThermalChart";
import { TrackerGrid } from "../components/TrackerGrid";
import {
  activeWorkspaceTab,
  bootError,
  dryRun,
  isBusy,
  profile,
  selectedPrinter,
  showDeviceSheet,
  snapshot,
  startEngineAction,
  stopActiveTask,
  updateProfile,
  type WorkspaceTab,
} from "../store/appStore";
import { formatDuration, tr, trDynamic } from "../store/i18n";
import {
  Badge,
  Button,
  Card,
  Icon,
  NumberInput,
  Progress,
  Sheet,
  Switch,
  Tabs,
  type BadgeTone,
} from "../ui";

function phaseTone(): BadgeTone {
  const phase = snapshot().phase;
  if (phase === "ramping" || phase === "discovering" || phase === "connecting") return "info";
  if (
    phase === "holding" ||
    phase === "finalHold" ||
    phase === "pausedStale" ||
    phase === "coolingDown" ||
    phase === "sendingTcalOff"
  ) {
    return "warning";
  }
  if (phase === "completed") return "success";
  if (phase === "failed") return "danger";
  return "neutral";
}

function MetricTile(props: {
  label: string;
  value: string;
  sub?: string;
  testID?: string;
  narrow?: boolean;
}) {
  return (
    <View
      class={`${props.narrow ? "min-w-52" : "min-w-40"} flex-1 gap-0.5 rounded-(--radius) border border-border bg-background px-3 py-2`}
    >
      <Text class="text-(length:--type-xs) text-muted-foreground">{props.label}</Text>
      <Text
        testID={props.testID}
        style={{ numberOfLines: 1 }}
        class="truncate font-mono text-(length:--type-lg) font-semibold text-foreground tabular-nums"
      >
        {props.value}
      </Text>
      <If when={props.sub && props.sub.length > 0}>
        <Text
          style={{ numberOfLines: 1 }}
          class="truncate font-mono text-(length:--type-xs) text-muted-foreground tabular-nums"
        >
          {props.sub}
        </Text>
      </If>
    </View>
  );
}

export function WorkbenchPage(props: { narrow: boolean }) {
  const workspaceTabs = () => [
    {
      value: "monitor" as WorkspaceTab,
      label: tr("tabs.monitor"),
      icon: "activity" as const,
      testID: "tab-monitor",
    },
    {
      value: "trackers" as WorkspaceTab,
      label: tr("tabs.trackers", { count: snapshot().trackers.length }),
      icon: "cpu" as const,
      testID: "tab-trackers",
    },
    {
      value: "profile" as WorkspaceTab,
      label: tr("tabs.profile"),
      icon: "sliders" as const,
      testID: "tab-profile",
    },
  ];

  const trackerMeanDisplay = () => {
    const mean = snapshot().trackerMeanC;
    return mean !== null ? `${mean.toFixed(1)} °C` : "-- °C";
  };

  const trackerRangeDisplay = () => {
    const s = snapshot();
    if (s.trackerMinC === null || s.trackerMaxC === null) return "";
    return tr("hero.trackerRange", {
      min: s.trackerMinC.toFixed(1),
      max: s.trackerMaxC.toFixed(1),
    });
  };

  const rateDisplay = () => {
    const s = snapshot();
    const cur = s.measuredRateCPerMin !== null ? s.measuredRateCPerMin.toFixed(2) : "--";
    const tgt = (s.targetRateCPerMin ?? profile().targetRateCPerMin).toFixed(2);
    return `${cur} / ${tgt} °C/m`;
  };

  const rateSubDisplay = () => {
    const off = snapshot().ambientOffsetC;
    if (off === null) return "";
    const formatted = `${off >= 0 ? "+" : ""}${off.toFixed(1)}`;
    return tr("hero.ambientOffset", { offset: formatted });
  };

  const bedDisplay = () => {
    const s = snapshot();
    const act = s.bedActualC !== null ? s.bedActualC.toFixed(1) : "--";
    const cmd = s.bedTargetC !== null ? `${s.bedTargetC}` : "--";
    return `${act} / ${cmd} °C`;
  };

  const holdDisplay = () => {
    const s = snapshot();
    if (s.holdTargetSeconds > 0) {
      return `${formatDuration(s.holdElapsedSeconds)} / ${formatDuration(s.holdTargetSeconds)}`;
    }
    if (s.etaSeconds !== null && isBusy()) {
      return `${tr("hero.eta")} ${formatDuration(s.etaSeconds)}`;
    }
    return "--:--";
  };

  const holdSubDisplay = () => {
    const s = snapshot();
    if (s.holdPaused && s.holdPauseReason) {
      return tr("hero.holdPaused", { reason: s.holdPauseReason });
    }
    if (s.currentStepIndex !== null && s.totalSteps !== null && s.totalSteps > 1) {
      return tr("hero.step", { current: s.currentStepIndex, total: s.totalSteps });
    }
    if (s.etaSeconds !== null && s.holdTargetSeconds > 0 && isBusy()) {
      return `${tr("hero.eta")} ${formatDuration(s.etaSeconds)}`;
    }
    return "";
  };

  const canStart = () => !isBusy() && (dryRun() || selectedPrinter() !== null);

  const renderMainColumn = () => (
    <>
      <Card class="shrink-0 gap-2.5 p-3.5">
          <View class="flex-row flex-wrap items-center justify-between gap-2.5">
            <View class="min-w-64 flex-1 flex-row items-center gap-2">
              <Badge
                testID="phase-badge"
                label={trDynamic(`phase.${snapshot().phase}`)}
                tone={phaseTone()}
                icon="thermometer"
              />
              <Text class="min-w-0 flex-1 text-(length:--type-sm) font-medium text-foreground">
                {trDynamic(snapshot().messageKey)}
              </Text>
            </View>

            <View
              class={`${props.narrow ? "w-full justify-between" : "max-w-full"} min-w-0 flex-row flex-wrap items-center gap-2`}
            >
              <View class="flex-row flex-wrap items-center gap-2">
                <Switch
                  testID="simulation-switch"
                  size="sm"
                  checked={dryRun()}
                  disabled={isBusy()}
                  label={tr("hero.simulation")}
                  onChange={(e) => dryRun.set(e.checked)}
                />

                <If when={dryRun()}>
                  <View class="flex-row items-center gap-1.5">
                    <Text class="text-(length:--type-xs) text-muted-foreground">
                      {tr("hero.simAmbient")}
                    </Text>
                    <View class="w-36">
                      <NumberInput
                        testID="sim-ambient-input"
                        size="sm"
                        value={profile().simAmbientC}
                        min={5}
                        max={38}
                        step={1}
                        unit="°C"
                        disabled={isBusy()}
                        accessibilityLabel={tr("hero.simAmbient")}
                        onChange={(e) => {
                          if (e.value !== null) updateProfile({ simAmbientC: e.value });
                        }}
                      />
                    </View>
                  </View>
                </If>
              </View>

              <View class="flex-row flex-wrap items-center gap-2">
                <Button
                  testID="start-calibration-btn"
                  variant="primary"
                  size="md"
                  icon="play"
                  label={tr("hero.start")}
                  disabled={!canStart()}
                  onPress={() => void startEngineAction("calibrate")}
                />

                <Button
                  testID="stop-heat-btn"
                  variant="danger"
                  size="md"
                  icon="square"
                  label={tr("hero.stop")}
                  disabled={!isBusy()}
                  onPress={() => void stopActiveTask()}
                />
              </View>
            </View>
          </View>

          <If when={dryRun()}>
            <View
              testID="simulation-banner"
              class="flex-row items-center gap-2 rounded-(--radius) border border-info/30 bg-info-soft px-3 py-1.5"
            >
              <Icon name="info" size={15} tone="info" />
              <Text class="min-w-0 flex-1 text-(length:--type-xs) font-medium text-info">
                {tr("hero.simulationBanner")}
              </Text>
            </View>
          </If>

          <If when={bootError()}>
            {(err) => (
              <View class="flex-row items-center gap-2 rounded-(--radius) border border-destructive/40 bg-danger-soft px-3 py-1.5">
                <Icon name="alert-circle" size={15} tone="danger-text" />
                <Text class="min-w-0 flex-1 text-(length:--type-xs) text-danger-text">{err()}</Text>
              </View>
            )}
          </If>

          <If when={snapshot().status === "failed" && snapshot().messageDetail}>
            <View class="flex-row items-center gap-2 rounded-(--radius) border border-destructive/40 bg-danger-soft px-3 py-1.5">
              <Icon name="alert-circle" size={15} tone="danger-text" />
              <Text class="min-w-0 flex-1 text-(length:--type-xs) font-medium text-danger-text">
                {snapshot().messageDetail}
              </Text>
            </View>
          </If>

          <If when={snapshot().bedOffConfirmed === true}>
            <View
              testID="bed-off-confirmed-banner"
              class="flex-row items-center gap-2 rounded-(--radius) border border-success/35 bg-success-soft px-3 py-1.5"
            >
              <Icon name="shield-check" size={15} tone="success" />
              <Text class="min-w-0 flex-1 text-(length:--type-xs) font-medium text-success">
                {tr("hero.safetyConfirmed")}
              </Text>
            </View>
          </If>

          <If when={snapshot().bedOffConfirmed === false}>
            <View
              testID="bed-off-unconfirmed-banner"
              class="flex-row items-center gap-2 rounded-(--radius) border border-destructive/50 bg-danger-soft px-3 py-2"
            >
              <Icon name="alert-triangle" size={16} tone="danger-text" />
              <Text class="min-w-0 flex-1 text-(length:--type-xs) font-semibold text-danger-text">
                {tr("hero.safetyUnconfirmed")}
              </Text>
            </View>
          </If>

          <If when={snapshot().tcalOffFailed}>
            <View class="flex-row flex-wrap items-center justify-between gap-2 rounded-(--radius) border border-warning/40 bg-warning-soft px-3 py-1.5">
              <View class="min-w-0 flex-1 flex-row items-center gap-2">
                <Icon name="alert-triangle" size={15} tone="warning" />
                <Text class="min-w-0 flex-1 text-(length:--type-xs) font-medium text-warning">
                  {tr("hero.tcalFailed")}
                </Text>
              </View>
              <Button
                testID="retry-tcal-off-btn"
                size="sm"
                variant="outline"
                icon="plug-zap"
                label={tr("hero.retryTcalOff")}
                disabled={isBusy()}
                onPress={() => void startEngineAction("sendTcalOff")}
              />
            </View>
          </If>

          <View class="flex-row flex-wrap gap-2">
            <MetricTile
              testID="metric-tracker-mean"
              label={tr("hero.trackerAvg")}
              value={trackerMeanDisplay()}
              sub={trackerRangeDisplay()}
              narrow={props.narrow}
            />
            <MetricTile
              testID="metric-rate"
              label={tr("hero.rate")}
              value={rateDisplay()}
              sub={rateSubDisplay()}
              narrow={props.narrow}
            />
            <MetricTile
              testID="metric-bed"
              label={tr("hero.bed")}
              value={bedDisplay()}
              narrow={props.narrow}
            />
            <MetricTile
              testID="metric-hold"
              label={tr("hero.hold")}
              value={holdDisplay()}
              sub={holdSubDisplay()}
              narrow={props.narrow}
            />
          </View>

          <If when={isBusy()}>
            <Progress
              value={snapshot().progressPercent ?? undefined}
              indeterminate={snapshot().progressPercent === null}
              tone={snapshot().holdPaused ? "warning" : "primary"}
              accessibilityLabel={trDynamic(`phase.${snapshot().phase}`)}
            />
          </If>
        </Card>

      <View class={props.narrow ? "gap-2" : "min-h-0 flex-1 gap-2"}>
        <View class="flex-row flex-wrap items-center justify-between gap-2">
          <Tabs
            options={workspaceTabs()}
            value={activeWorkspaceTab()}
            onChange={(e) => activeWorkspaceTab.set(e.value)}
          />
          <Text class="hidden text-(length:--type-xs) text-muted-foreground lg:flex">
            {tr("app.experimental")}
          </Text>
        </View>

        <View class={props.narrow ? "h-72" : "min-h-0 flex-1"}>
          <If when={activeWorkspaceTab() === "monitor"}>
            <ThermalChart narrow={props.narrow} />
          </If>
          <If when={activeWorkspaceTab() === "trackers"}>
            <TrackerGrid />
          </If>
          <If when={activeWorkspaceTab() === "profile"}>
            <ProfileConfig />
          </If>
        </View>
      </View>

      <LogConsole />
    </>
  );

  return (
    <View class="min-h-0 flex-1 flex-row bg-background">
      <If when={!props.narrow}>
        <View class="w-72 shrink-0 border-r border-border">
          <DeviceRail />
        </View>
      </If>

      <If when={props.narrow}>
        <Sheet
          open={showDeviceSheet()}
          onOpenChange={(e) => showDeviceSheet.set(e.open)}
          side="left"
          accessibilityLabel={tr("app.devices")}
        >
          <DeviceRail inSheet />
        </Sheet>
      </If>

      <If
        when={props.narrow}
        else={<View class="min-w-0 min-h-0 flex-1 gap-3 p-3.5">{renderMainColumn()}</View>}
      >
        <Scroll class="min-w-0 min-h-0 flex-1" contentClass="gap-3 p-3.5">
          {renderMainColumn()}
        </Scroll>
      </If>
    </View>
  );
}
