import { Scroll, signal, Text, View } from "nsh";
import { FileDialog, isAvailable as isDesktopAvailable } from "nsh/desktop";

import {
  isBusy,
  profile,
  suggestCsvFilename,
  updateProfile,
} from "../store/appStore";
import { tr } from "../store/i18n";
import type { CalibrationMode } from "../transport";
import {
  Button,
  Card,
  Collapsible,
  Field,
  Input,
  NumberInput,
  Switch,
  Tabs,
} from "../ui";

export function ProfileConfig() {
  const showAdvanced = signal(false);

  const modeOptions = () => [
    {
      value: "smoothRamp" as CalibrationMode,
      label: tr("profile.mode.smooth"),
      icon: "trending-up" as const,
      testID: "mode-smooth-tab",
    },
    {
      value: "stepHold" as CalibrationMode,
      label: tr("profile.mode.step"),
      icon: "layers" as const,
      testID: "mode-step-tab",
    },
  ];

  const handleBrowseCsv = async () => {
    if (!isDesktopAvailable || isBusy()) return;
    try {
      const current = profile().csvPath?.trim();
      const chosen = await FileDialog.saveFile({
        fileName: current || "temp_cal.csv",
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
      if (chosen) {
        updateProfile({ csvPath: chosen });
      }
    } catch {
      // User dismissed or dialog unavailable.
    }
  };

  return (
    <Card class="min-h-0 flex-1 overflow-hidden p-0">
      <Scroll class="flex-1" fadingEdgeLength={12} contentClass="gap-4 p-4">
        <View class="gap-2">
          <Text class="text-(length:--type-xs) font-semibold text-muted-foreground">
            {tr("profile.mode")}
          </Text>
          <Tabs
            options={modeOptions()}
            value={profile().mode}
            onChange={(e) => {
              if (!isBusy()) updateProfile({ mode: e.value });
            }}
          />
          <Text class="text-(length:--type-xs) text-muted-foreground">
            {profile().mode === "smoothRamp"
              ? tr("profile.modeDesc.smooth")
              : tr("profile.modeDesc.step")}
          </Text>
        </View>

        <View class="flex-row flex-wrap gap-3">
          <Field label={tr("profile.startTemp")} class="min-w-44 flex-1">
            <NumberInput
              testID="input-start-temp"
              value={profile().startTempC}
              min={0}
              max={100}
              step={0.5}
              unit="°C"
              disabled={isBusy()}
              onChange={(e) => {
                if (e.value !== null) updateProfile({ startTempC: e.value });
              }}
            />
          </Field>

          <Field
            label={tr("profile.endTemp")}
            help={tr("profile.endTempHelp")}
            class="min-w-48 flex-1"
          >
            <NumberInput
              testID="input-end-temp"
              value={profile().endTempC}
              min={15}
              max={80}
              step={0.5}
              unit="°C"
              disabled={isBusy()}
              onChange={(e) => {
                if (e.value !== null) updateProfile({ endTempC: e.value });
              }}
            />
          </Field>

          <Field
            label={tr("profile.targetRate")}
            help={tr("profile.targetRateHelp")}
            class="min-w-48 flex-1"
          >
            <NumberInput
              testID="input-target-rate"
              value={profile().targetRateCPerMin}
              min={0.1}
              max={2.0}
              step={0.1}
              unit="°C/m"
              disabled={isBusy()}
              onChange={(e) => {
                if (e.value !== null) updateProfile({ targetRateCPerMin: e.value });
              }}
            />
          </Field>
        </View>

        <View class="flex-row flex-wrap gap-3">
          <Field label={tr("profile.finalHold")} class="min-w-44 flex-1">
            <NumberInput
              testID="input-final-hold"
              value={profile().finalHoldSeconds}
              min={0}
              max={3600}
              step={15}
              unit="s"
              disabled={isBusy()}
              onChange={(e) => {
                if (e.value !== null) updateProfile({ finalHoldSeconds: Math.round(e.value) });
              }}
            />
          </Field>

          <Field label={tr("profile.maxBed")} class="min-w-44 flex-1">
            <NumberInput
              testID="input-max-bed"
              value={profile().maxBedTempC}
              min={30}
              max={110}
              step={1}
              unit="°C"
              disabled={isBusy()}
              onChange={(e) => {
                if (e.value !== null) updateProfile({ maxBedTempC: Math.round(e.value) });
              }}
            />
          </Field>

          <If when={profile().mode === "stepHold"}>
            <Field label={tr("profile.stepSize")} class="min-w-40 flex-1">
              <NumberInput
                value={profile().stepTempC}
                min={0.5}
                max={10}
                step={0.5}
                unit="°C"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ stepTempC: e.value });
                }}
              />
            </Field>
            <Field label={tr("profile.stepHold")} class="min-w-40 flex-1">
              <NumberInput
                value={profile().stepHoldSeconds}
                min={10}
                max={1800}
                step={15}
                unit="s"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ stepHoldSeconds: Math.round(e.value) });
                }}
              />
            </Field>
          </If>
        </View>

        <Field label={tr("profile.csvPath")}>
          <View class="flex-row flex-wrap items-center gap-2">
            <Input
              testID="input-csv-path"
              class="min-w-52 flex-1"
              value={profile().csvPath ?? ""}
              placeholder={tr("profile.csvPlaceholder")}
              disabled={isBusy()}
              onChange={(e) => updateProfile({ csvPath: e.value.trim() || null })}
            />
            <Button
              testID="csv-auto-btn"
              size="md"
              variant="outline"
              icon="file-spreadsheet"
              label={tr("profile.csvAuto")}
              disabled={isBusy()}
              onPress={suggestCsvFilename}
            />
            <If when={isDesktopAvailable}>
              <Button
                size="md"
                variant="outline"
                icon="folder"
                label={tr("profile.csvBrowse")}
                disabled={isBusy()}
                onPress={() => void handleBrowseCsv()}
              />
            </If>
          </View>
        </Field>

        <Collapsible
          testID="advanced-collapsible"
          open={showAdvanced()}
          onOpenChange={(v) => showAdvanced.set(v)}
          label={tr("profile.advanced")}
          summary={tr("profile.advancedSummary", {
            tol: profile().holdToleranceC.toFixed(1),
            min: profile().finalTrackerMinC.toFixed(1),
            tcal: profile().finalTcalAutoOff ? tr("common.on") : tr("common.off"),
          })}
        >
          <View class="flex-row flex-wrap gap-3">
            <Field label={tr("profile.holdTol")} class="min-w-40 flex-1">
              <NumberInput
                value={profile().holdToleranceC}
                min={0.25}
                max={3.0}
                step={0.1}
                unit="°C"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ holdToleranceC: e.value });
                }}
              />
            </Field>
            <Field label={tr("profile.finalMin")} class="min-w-40 flex-1">
              <NumberInput
                value={profile().finalTrackerMinC}
                min={20}
                max={75}
                step={0.5}
                unit="°C"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ finalTrackerMinC: e.value });
                }}
              />
            </Field>
            <Field label={tr("profile.bedTol")} class="min-w-40 flex-1">
              <NumberInput
                value={profile().finalBedTrackingToleranceC}
                min={0.2}
                max={5.0}
                step={0.2}
                unit="°C"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ finalBedTrackingToleranceC: e.value });
                }}
              />
            </Field>
          </View>

          <View class="flex-row flex-wrap gap-3">
            <Field label={tr("profile.discoverSec")} class="min-w-36 flex-1">
              <NumberInput
                value={profile().discoverSeconds}
                min={1}
                max={30}
                step={1}
                unit="s"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ discoverSeconds: e.value });
                }}
              />
            </Field>
            <Field label={tr("profile.staleSec")} class="min-w-36 flex-1">
              <NumberInput
                value={profile().staleSeconds}
                min={2}
                max={60}
                step={1}
                unit="s"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ staleSeconds: e.value });
                }}
              />
            </Field>
            <Field label={tr("profile.staleResetSec")} class="min-w-36 flex-1">
              <NumberInput
                value={profile().staleResetSeconds}
                min={5}
                max={120}
                step={5}
                unit="s"
                disabled={isBusy()}
                onChange={(e) => {
                  if (e.value !== null) updateProfile({ staleResetSeconds: e.value });
                }}
              />
            </Field>
          </View>

          <Field label={tr("profile.trackerIds")} help={tr("profile.trackerIdsHelp")}>
            <Input
              value={profile().trackerIds}
              placeholder="all"
              disabled={isBusy()}
              onChange={(e) => updateProfile({ trackerIds: e.value })}
            />
          </Field>

          <Switch
            checked={profile().finalTcalAutoOff}
            disabled={isBusy()}
            label={tr("profile.tcalAutoOff")}
            onChange={(e) => updateProfile({ finalTcalAutoOff: e.checked })}
          />

          <If when={profile().finalTcalAutoOff}>
            <Field label={tr("profile.tcalCommand")}>
              <Input
                value={profile().tcalOffCommand}
                disabled={isBusy()}
                onChange={(e) => updateProfile({ tcalOffCommand: e.value })}
              />
            </Field>
          </If>

          <Switch
            checked={profile().turnOffHeatOnFinish}
            disabled={isBusy()}
            label={tr("profile.turnOffHeat")}
            onChange={(e) => updateProfile({ turnOffHeatOnFinish: e.checked })}
          />
        </Collapsible>
      </Scroll>
    </Card>
  );
}
