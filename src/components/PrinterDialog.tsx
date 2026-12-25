import { batch, Scroll, signal, Text, View } from "nsh";

import {
  deletePrinterConfig,
  discoveredPrinters,
  discoveringLan,
  lanScanCompleted,
  printers,
  savePrinterConfig,
  scanLanPrinters,
  showPrinterDialog,
} from "../store/appStore";
import { tr } from "../store/i18n";
import type { DiscoveredPrinter, PrinterView } from "../transport";
import {
  AlertDialog,
  Badge,
  Button,
  Collapsible,
  Dialog,
  Field,
  Icon,
  IconButton,
  Input,
  NumberInput,
  Separator,
  Switch,
} from "../ui";

export function PrinterDialog() {
  const editingSelector = signal<string | null>(null);
  const idDraft = signal("");
  const nameDraft = signal("");
  const hostDraft = signal("");
  const serialDraft = signal("");
  const accessCodeDraft = signal("");
  const revealCode = signal(false);
  const portDraft = signal(8883);
  const verifyTlsDraft = signal(false);
  const fingerprintDraft = signal("");
  const showTlsOptions = signal(false);
  const saving = signal(false);
  const formError = signal<string | null>(null);

  const resetForm = () => {
    batch(() => {
      editingSelector.set(null);
      idDraft.set("");
      nameDraft.set("");
      hostDraft.set("");
      serialDraft.set("");
      accessCodeDraft.set("");
      revealCode.set(false);
      portDraft.set(8883);
      verifyTlsDraft.set(false);
      fingerprintDraft.set("");
      formError.set(null);
    });
  };

  const loadForEdit = (p: PrinterView) => {
    batch(() => {
      editingSelector.set(p.selector);
      idDraft.set(p.id ?? "");
      nameDraft.set(p.name ?? "");
      hostDraft.set(p.host ?? "");
      serialDraft.set("");
      accessCodeDraft.set("");
      revealCode.set(false);
      portDraft.set(p.port);
      verifyTlsDraft.set(p.verifyTls);
      fingerprintDraft.set(p.tlsFingerprint ?? "");
      formError.set(null);
    });
  };

  const fillFromDiscovered = (d: DiscoveredPrinter) => {
    const suffix = d.maskedSerial.replace(/[^a-zA-Z0-9]/g, "").slice(-4) || "lan";
    batch(() => {
      hostDraft.set(d.host);
      serialDraft.set("");
      portDraft.set(d.port);
      if (!idDraft().trim()) {
        idDraft.set(`bambu-${suffix.toLowerCase()}`);
      }
      if (!nameDraft().trim()) {
        nameDraft.set(`Bambu ${suffix}`);
      }
      formError.set(null);
    });
  };

  const handleSave = async () => {
    if (!idDraft().trim() && !nameDraft().trim()) {
      formError.set(tr("dialog.printers.id"));
      return;
    }
    saving.set(true);
    formError.set(null);
    const ok = await savePrinterConfig({
      existingSelector: editingSelector(),
      id: idDraft().trim() || null,
      name: nameDraft().trim() || null,
      host: hostDraft().trim() || null,
      serial: serialDraft().trim() || null,
      accessCode: accessCodeDraft().trim() || null,
      port: portDraft(),
      verifyTls: verifyTlsDraft(),
      tlsFingerprint: fingerprintDraft().trim() || null,
    });
    saving.set(false);
    if (ok) {
      resetForm();
    }
  };

  const handleDelete = async (p: PrinterView) => {
    const label = p.name ?? p.selector;
    const result = await AlertDialog.show({
      title: tr("dialog.printers.confirmDeleteTitle"),
      description: tr("dialog.printers.confirmDeleteMsg", { name: label }),
      actions: [
        { id: "cancel", label: tr("dialog.printers.cancel"), role: "cancel" },
        { id: "delete", label: tr("dialog.printers.delete"), role: "destructive" },
      ],
    });
    if (result.action === "delete") {
      await deletePrinterConfig(p.selector);
      if (editingSelector() === p.selector) {
        resetForm();
      }
    }
  };

  return (
    <Dialog
      open={showPrinterDialog()}
      onOpenChange={(e) => showPrinterDialog.set(e.open)}
      title={tr("dialog.printers.title")}
      description={tr("dialog.printers.desc")}
      class="max-w-2xl"
      footer={
        <View class="flex-row items-center gap-2">
          <If when={editingSelector() !== null}>
            <Button
              size="sm"
              variant="ghost"
              label={tr("dialog.printers.cancel")}
              onPress={resetForm}
            />
          </If>
          <Button
            testID="printer-dialog-close"
            size="sm"
            variant="outline"
            label={tr("dialog.printers.close")}
            onPress={() => showPrinterDialog.set(false)}
          />
          <Button
            testID="printer-dialog-save"
            size="sm"
            variant="primary"
            icon="save"
            busy={saving()}
            label={tr("dialog.printers.save")}
            onPress={() => void handleSave()}
          />
        </View>
      }
    >
      <Scroll style={{ maxHeight: 480 }} contentClass="gap-4 pr-1">
        <View class="gap-2">
          <View class="flex-row items-center justify-between gap-2">
            <Text class="text-(length:--type-xs) font-semibold text-muted-foreground">
              {tr("dialog.printers.scan")}
            </Text>
            <Button
              testID="lan-scan-btn"
              size="sm"
              variant="secondary"
              icon="radar"
              busy={discoveringLan()}
              label={
                discoveringLan()
                  ? tr("dialog.printers.scanning")
                  : tr("dialog.printers.scan")
              }
              onPress={() => void scanLanPrinters(portDraft())}
            />
          </View>

          <If when={discoveredPrinters().length > 0}>
            <View class="gap-1.5">
              <Each of={discoveredPrinters()} key={(d) => `${d.host}:${d.maskedSerial}`}>
                {(item) => (
                  <View class="flex-row items-center justify-between gap-2 rounded-(--radius) border border-border bg-muted/40 px-3 py-2">
                    <View class="min-w-0 flex-1 gap-0.5">
                      <Text class="font-mono text-(length:--type-sm) font-medium text-foreground">
                        {item().host}:{item().port}
                      </Text>
                      <Text class="font-mono text-(length:--type-xs) text-muted-foreground">
                        SN {item().maskedSerial} · {item().source}
                      </Text>
                    </View>
                    <Button
                      size="sm"
                      variant="outline"
                      label={tr("dialog.printers.useFound")}
                      onPress={() => fillFromDiscovered(item())}
                    />
                  </View>
                )}
              </Each>
            </View>
          </If>

          <If when={lanScanCompleted() && discoveredPrinters().length === 0}>
            <Text class="text-(length:--type-xs) text-muted-foreground">
              {tr("dialog.printers.scanEmpty")}
            </Text>
          </If>
        </View>

        <If when={printers().length > 0}>
          <Separator />
          <View class="gap-1.5">
            <Each of={printers()} key={(p) => p.selector}>
              {(item) => (
                <View class="flex-row items-center justify-between gap-2 rounded-(--radius) border border-border bg-card px-3 py-2">
                  <View class="min-w-0 flex-1 gap-0.5">
                    <View class="flex-row items-center gap-2">
                      <Text class="text-(length:--type-sm) font-semibold text-foreground">
                        {item().name ?? item().selector}
                      </Text>
                      <Badge
                        label={item().hasAccessCode ? tr("rail.lanKey") : tr("rail.noKey")}
                        tone={item().hasAccessCode ? "success" : "warning"}
                      />
                    </View>
                    <Text class="font-mono text-(length:--type-xs) text-muted-foreground">
                      {item().host ?? tr("rail.lanAuto")}:{item().port}
                      {item().maskedSerial ? ` · ${item().maskedSerial}` : ""}
                    </Text>
                  </View>
                  <View class="flex-row items-center gap-1">
                    <IconButton
                      icon="pencil"
                      size="sm"
                      variant="ghost"
                      accessibilityLabel={tr("dialog.printers.edit")}
                      onPress={() => loadForEdit(item())}
                    />
                    <IconButton
                      icon="trash"
                      size="sm"
                      variant="danger-soft"
                      accessibilityLabel={tr("dialog.printers.delete")}
                      onPress={() => void handleDelete(item())}
                    />
                  </View>
                </View>
              )}
            </Each>
          </View>
        </If>

        <Separator />

        <View class="gap-3">
          <View class="flex-row items-center gap-1.5">
            <Icon name={editingSelector() ? "pencil" : "plus"} size={14} tone="primary" />
            <Text class="text-(length:--type-sm) font-semibold text-foreground">
              {editingSelector()
                ? `${tr("dialog.printers.edit")}: ${editingSelector()}`
                : tr("dialog.printers.addNew")}
            </Text>
          </View>

          <View class="flex-row flex-wrap gap-3">
            <Field label={tr("dialog.printers.id")} class="min-w-40 flex-1">
              <Input
                testID="printer-id-input"
                value={idDraft()}
                placeholder="a1-mini"
                onChange={(e) => idDraft.set(e.value)}
              />
            </Field>
            <Field label={tr("dialog.printers.name")} class="min-w-44 flex-1">
              <Input
                testID="printer-name-input"
                value={nameDraft()}
                placeholder="Bambu A1"
                onChange={(e) => nameDraft.set(e.value)}
              />
            </Field>
          </View>

          <View class="flex-row flex-wrap gap-3">
            <Field label={tr("dialog.printers.host")} class="min-w-48 flex-1">
              <Input
                testID="printer-host-input"
                value={hostDraft()}
                placeholder="192.168.1.100"
                onChange={(e) => hostDraft.set(e.value)}
              />
            </Field>
            <Field label={tr("dialog.printers.port")} class="w-36">
              <NumberInput
                value={portDraft()}
                min={1}
                max={65535}
                step={1}
                onChange={(e) => {
                  if (e.value !== null) portDraft.set(Math.round(e.value));
                }}
              />
            </Field>
          </View>

          <View class="flex-row flex-wrap gap-3">
            <Field label={tr("dialog.printers.serial")} class="min-w-48 flex-1">
              <Input
                testID="printer-serial-input"
                value={serialDraft()}
                placeholder={editingSelector() ? tr("dialog.printers.serialKeep") : "0309AA…"}
                onChange={(e) => serialDraft.set(e.value)}
              />
            </Field>
            <Field label={tr("dialog.printers.accessCode")} class="min-w-48 flex-1">
              <View class="flex-row items-center gap-1.5">
                <Input
                  testID="printer-code-input"
                  class="min-w-0 flex-1"
                  value={accessCodeDraft()}
                  masked={!revealCode()}
                  placeholder={
                    editingSelector() ? tr("dialog.printers.accessCodeKeep") : "12345678"
                  }
                  onChange={(e) => accessCodeDraft.set(e.value)}
                />
                <IconButton
                  icon={revealCode() ? "eye-off" : "eye"}
                  size="md"
                  variant="outline"
                  accessibilityLabel={
                    revealCode() ? tr("dialog.printers.hideCode") : tr("dialog.printers.showCode")
                  }
                  onPress={() => revealCode.update((v) => !v)}
                />
              </View>
            </Field>
          </View>

          <Collapsible
            open={showTlsOptions()}
            onOpenChange={(v) => showTlsOptions.set(v)}
            label="TLS"
            summary={
              verifyTlsDraft()
                ? tr("dialog.printers.tlsSystemCa")
                : tr("dialog.printers.tlsSelfSigned")
            }
          >
            <Switch
              checked={verifyTlsDraft()}
              label={tr("dialog.printers.verifyTls")}
              onChange={(e) => verifyTlsDraft.set(e.checked)}
            />
            <Field label={tr("dialog.printers.fingerprint")}>
              <Input
                value={fingerprintDraft()}
                placeholder={tr("dialog.printers.fingerprintPlaceholder")}
                onChange={(e) => fingerprintDraft.set(e.value)}
              />
            </Field>
          </Collapsible>

          <If when={formError()}>
            {(err) => (
              <Text class="text-(length:--type-xs) font-medium text-danger-text">{err()}</Text>
            )}
          </If>
        </View>
      </Scroll>
    </Dialog>
  );
}
