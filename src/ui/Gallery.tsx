import { Scroll, signal, Text, View } from "nsh";
import {
  Badge,
  Button,
  Card,
  CardDescription,
  CardHeader,
  CardTitle,
  Checkbox,
  Collapsible,
  Dialog,
  EmptyState,
  Field,
  Icon,
  IconButton,
  Input,
  NumberInput,
  Progress,
  Select,
  Separator,
  Switch,
  Tabs,
  Tooltip,
} from "./index";

/** Visual verification page rendering every `src/ui/` component in its variants and states. */
export function UiGallery(props: { onBack: () => void }) {
  const sampleText = signal("192.168.1.123");
  const sampleNum = signal<number | null>(45);
  const sampleSwitch = signal(true);
  const sampleCheck = signal(true);
  const sampleSelect = signal<string | null>("smooth");
  const sampleTab = signal<"smooth" | "step">("smooth");
  const sampleOpen = signal(true);
  const dialogOpen = signal(false);

  return (
    <Scroll class="flex-1" contentClass="gap-6 p-6 max-w-4xl">
      <View class="flex-row items-center justify-between gap-3">
        <View class="gap-1">
          <Text role="header" class="text-(length:--type-xl) font-semibold text-foreground">
            UI Component Gallery
          </Text>
          <Text class="text-(length:--type-sm) text-muted-foreground">
            All app-owned controls built on nsh/base with semantic theme tokens.
          </Text>
        </View>
        <Button variant="outline" size="sm" icon="close" label="Close" onPress={props.onBack} />
      </View>

      <Card>
        <CardHeader>
          <CardTitle>Buttons &amp; Icon Buttons</CardTitle>
          <CardDescription>Variants, sizes, loading, and disabled states.</CardDescription>
        </CardHeader>
        <View class="flex-row flex-wrap items-center gap-2">
          <Button variant="primary" icon="play" label="Primary" onPress={() => {}} />
          <Button variant="secondary" icon="plug-zap" label="Secondary" onPress={() => {}} />
          <Button variant="outline" icon="radar" label="Outline" onPress={() => {}} />
          <Button variant="ghost" label="Ghost" onPress={() => {}} />
          <Button variant="danger" icon="square" label="Danger" onPress={() => {}} />
          <Button variant="danger-soft" icon="trash" label="Danger soft" onPress={() => {}} />
          <Button variant="primary" label="Busy" busy onPress={() => {}} />
          <Button variant="secondary" label="Disabled" disabled onPress={() => {}} />
        </View>
        <View class="flex-row flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" label="Small" onPress={() => {}} />
          <Button variant="outline" size="md" label="Medium" onPress={() => {}} />
          <Button variant="outline" size="lg" label="Large" onPress={() => {}} />
          <IconButton icon="refresh-cw" size="sm" variant="outline" accessibilityLabel="Refresh small" tooltip={<Tooltip label="Refresh" />} onPress={() => {}} />
          <IconButton icon="settings" size="md" variant="outline" accessibilityLabel="Settings medium" onPress={() => {}} />
          <IconButton icon="plus" size="lg" variant="secondary" accessibilityLabel="Add large" onPress={() => {}} />
        </View>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Badges &amp; Progress</CardTitle>
          <CardDescription>Status indicators always pair text with an icon.</CardDescription>
        </CardHeader>
        <View class="flex-row flex-wrap items-center gap-2">
          <Badge label="Idle" tone="neutral" icon="clock" />
          <Badge label="Heating" tone="info" icon="flame" />
          <Badge label="Holding" tone="warning" icon="pause" />
          <Badge label="Bed OFF Confirmed" tone="success" icon="shield-check" />
          <Badge label="Fault" tone="danger" icon="alert-circle" />
        </View>
        <View class="gap-2">
          <Progress value={64} tone="primary" accessibilityLabel="Primary progress" />
          <Progress value={82} tone="warning" accessibilityLabel="Hold progress" />
          <Progress value={100} tone="success" accessibilityLabel="Completed progress" />
          <Progress indeterminate tone="primary" accessibilityLabel="Indeterminate progress" />
        </View>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Inputs, Selection &amp; Disclosure</CardTitle>
        </CardHeader>
        <View class="flex-row flex-wrap gap-4">
          <Field label="Host IP" help="Private LAN address" class="min-w-52 flex-1">
            <Input value={sampleText()} onChange={({ value }) => sampleText.set(value)} accessibilityLabel="Host IP" />
          </Field>
          <Field label="Target Temperature" error="Must be at least 20 °C" class="min-w-44 flex-1">
            <NumberInput value={sampleNum()} onChange={({ value }) => sampleNum.set(value)} min={10} max={80} step={1} unit="°C" accessibilityLabel="Target Temperature" />
          </Field>
          <Field label="Profile" class="min-w-52 flex-1">
            <Select
              value={sampleSelect()}
              onChange={({ value }) => sampleSelect.set(value)}
              accessibilityLabel="Profile"
              items={[
                { value: "smooth", title: "Smooth Ramp" },
                { value: "step", title: "Step & Hold" },
              ]}
            />
          </Field>
        </View>
        <Separator />
        <View class="flex-row flex-wrap items-center gap-4">
          <Tabs
            value={sampleTab()}
            onChange={({ value }) => sampleTab.set(value)}
            options={[
              { value: "smooth", label: "Smooth Ramp", icon: "trending-up" },
              { value: "step", label: "Step & Hold", icon: "layers" },
            ]}
          />
          <Switch checked={sampleSwitch()} onChange={({ checked }) => sampleSwitch.set(checked)} label="Auto stop T-Cal" />
          <Checkbox checked={sampleCheck()} onChange={({ checked }) => sampleCheck.set(checked)} label="Simulation mode" />
          <Button variant="outline" size="sm" label="Open Dialog…" onPress={() => dialogOpen.set(true)} />
        </View>
        <Collapsible open={sampleOpen()} onOpenChange={sampleOpen.set} label="Advanced thermal parameters" summary="0.5 °C/min · cap 60 °C">
          <Text class="text-(length:--type-xs) text-muted-foreground">Disclosure body with spring reveal.</Text>
        </Collapsible>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Icons &amp; Empty State</CardTitle>
        </CardHeader>
        <View class="flex-row flex-wrap items-center gap-3">
          <Icon name="thermometer" size={20} tone="primary" />
          <Icon name="flame" size={20} tone="warning" />
          <Icon name="shield-check" size={20} tone="success" />
          <Icon name="alert-triangle" size={20} tone="danger-text" />
          <Icon name="printer" size={20} tone="foreground" />
          <Icon name="usb" size={20} tone="info" />
        </View>
        <EmptyState
          title="No trackers detected yet"
          description="Connect your SlimeNRF receiver and run a quick check to inspect live temperatures."
          action={<Button variant="secondary" size="sm" icon="radio" label="Read trackers" onPress={() => {}} />}
        />
      </Card>

      <Dialog
        open={dialogOpen()}
        onOpenChange={({ open }) => dialogOpen.set(open)}
        title="Sample dialog"
        description="Modal focus trap and Escape dismissal handled natively by nsh/base."
        footer={
          <>
            <Button variant="secondary" label="Cancel" onPress={() => dialogOpen.set(false)} />
            <Button variant="primary" label="Save" onPress={() => dialogOpen.set(false)} />
          </>
        }
      >
        <Text class="text-(length:--type-sm) text-foreground">Dialog body content.</Text>
      </Dialog>
    </Scroll>
  );
}

