import { computed, Scroll, Text, View } from "nsh";

import {
  configPath,
  devices,
  dryRun,
  isBusy,
  printers,
  profile,
  refreshLocalDevices,
  scanningDevices,
  selectedPrinter,
  showDeviceSheet,
  showPrinterDialog,
  startEngineAction,
  updateProfile,
} from "../store/appStore";
import { tr } from "../store/i18n";
import { Badge, Button, Field, Icon, IconButton, Select, Separator } from "../ui";

const AUTO_SERIAL_VALUE = "__auto__";

export function DeviceRail(props: { inSheet?: boolean }) {
  const printerItems = computed(() =>
    printers().map((p) => ({
      value: p.selector,
      title: p.name ? `${p.name} (${p.host ?? p.selector})` : p.selector,
    })),
  );

  const selectedPrinterObj = computed(() =>
    printers().find((p) => p.selector === selectedPrinter()) ?? null,
  );

  const serialItems = computed(() => {
    const items: Array<{ value: string; title: string }> = [
      { value: AUTO_SERIAL_VALUE, title: tr("rail.serialAuto") },
    ];
    for (const entry of devices().serialPorts) {
      const tag = entry.isSlimenrf ? ` (${tr("rail.slimeTag")})` : "";
      items.push({
        value: entry.port,
        title: `${entry.label}${tag}`,
      });
    }
    return items;
  });

  const serialSelectValue = () => {
    const cur = profile().receiverSerialPort.trim();
    return cur === "" ? AUTO_SERIAL_VALUE : cur;
  };

  const hidCount = () => devices().hidReceivers.length;

  return (
    <View class="flex-1 bg-sidebar">
      <Scroll class="flex-1" contentClass="gap-4 p-3.5">
        <View class="gap-2.5">
          <View class="flex-row items-center justify-between gap-2">
            <View class="flex-row items-center gap-1.5">
              <Icon name="printer" size={14} tone="primary" />
              <Text class="text-(length:--type-xs) font-semibold text-muted-foreground">
                {tr("rail.printerSection")}
              </Text>
            </View>
            <If when={props.inSheet}>
              <IconButton
                icon="close"
                size="sm"
                variant="ghost"
                accessibilityLabel={tr("dialog.printers.close")}
                onPress={() => showDeviceSheet.set(false)}
              />
            </If>
          </View>

          <If
            when={printerItems().length > 0}
            else={
              <Text class="text-(length:--type-xs) text-muted-foreground">
                {tr("rail.noPrinters")}
              </Text>
            }
          >
            <Select
              testID="printer-select"
              accessibilityLabel={tr("rail.printerSection")}
              placeholder={tr("rail.printerPlaceholder")}
              items={printerItems()}
              value={selectedPrinter()}
              disabled={isBusy()}
              onChange={(e) => selectedPrinter.set(e.value)}
            />
          </If>

          <If when={selectedPrinterObj()}>
            {(p) => (
              <View class="gap-1 rounded-(--radius) border border-border bg-card px-2.5 py-2">
                <View class="flex-row items-center justify-between gap-2">
                  <Text class="font-mono text-(length:--type-xs) text-foreground">
                    {p().host ?? tr("rail.lanAuto")}:{p().port}
                  </Text>
                  <Badge
                    label={p().hasAccessCode ? tr("rail.lanKey") : tr("rail.noKey")}
                    tone={p().hasAccessCode ? "success" : "warning"}
                  />
                </View>
                <If when={p().maskedSerial}>
                  <Text class="font-mono text-(length:--type-xs) text-muted-foreground">
                    SN {p().maskedSerial}
                  </Text>
                </If>
              </View>
            )}
          </If>

          <Button
            testID="manage-printers-btn"
            variant="outline"
            size="sm"
            icon="radar"
            label={tr("rail.managePrinters")}
            disabled={isBusy()}
            onPress={() => {
              showDeviceSheet.set(false);
              showPrinterDialog.set(true);
            }}
          />
        </View>

        <Separator />

        <View class="gap-2.5">
          <View class="flex-row items-center justify-between gap-2">
            <View class="flex-row items-center gap-1.5">
              <Icon name="usb" size={14} tone="primary" />
              <Text class="text-(length:--type-xs) font-semibold text-muted-foreground">
                {tr("rail.receiverSection")}
              </Text>
            </View>
            <IconButton
              testID="refresh-devices-btn"
              icon="refresh-cw"
              size="sm"
              variant="ghost"
              busy={scanningDevices()}
              disabled={isBusy()}
              accessibilityLabel={tr("rail.refreshDevices")}
              onPress={() => void refreshLocalDevices()}
            />
          </View>

          <Badge
            testID="hid-status-badge"
            class="self-start"
            label={
              hidCount() > 0
                ? tr("rail.hidFound", { count: hidCount() })
                : tr("rail.hidNone")
            }
            tone={hidCount() > 0 ? "success" : "neutral"}
            icon={hidCount() > 0 ? "radio" : "usb"}
          />

          <Field label={tr("rail.serialPort")}>
            <Select
              testID="serial-port-select"
              accessibilityLabel={tr("rail.serialPort")}
              items={serialItems()}
              value={serialSelectValue()}
              disabled={isBusy()}
              onChange={(e) => {
                updateProfile({
                  receiverSerialPort: e.value === AUTO_SERIAL_VALUE ? "" : (e.value ?? ""),
                });
              }}
            />
          </Field>
        </View>

        <Separator />

        <View class="gap-2">
          <Text class="text-(length:--type-xs) font-semibold text-muted-foreground">
            {tr("rail.diagnostics")}
          </Text>
          <Button
            testID="test-printer-btn"
            variant="secondary"
            size="sm"
            icon="wifi"
            label={tr("rail.testPrinter")}
            disabled={isBusy() || (!dryRun() && !selectedPrinter())}
            onPress={() => {
              showDeviceSheet.set(false);
              void startEngineAction("printerStatus");
            }}
          />
          <Button
            testID="check-trackers-btn"
            variant="secondary"
            size="sm"
            icon="thermometer"
            label={tr("rail.checkTrackers")}
            disabled={isBusy()}
            onPress={() => {
              showDeviceSheet.set(false);
              void startEngineAction("readTemp", { readSeconds: 8 });
            }}
          />
        </View>

        <If when={configPath().length > 0}>
          <Separator />
          <View class="gap-1">
            <Text class="text-(length:--type-xs) font-semibold text-muted-foreground">
              {tr("rail.configPath")}
            </Text>
            <Text class="font-mono text-(length:--type-xs) text-muted-foreground">
              {configPath()}
            </Text>
          </View>
        </If>
      </Scroll>
    </View>
  );
}
