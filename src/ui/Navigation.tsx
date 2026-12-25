import { computed, platform, split, Text, View, type JSX } from "nsh";
import {
  Collapsible as BaseCollapsible,
  Progress as BaseProgress,
  Select as BaseSelect,
  Tab as BaseTab,
  Tabs as BaseTabs,
  type ProgressProps as BaseProgressProps,
  type SelectProps as BaseSelectProps,
  type TabsProps as BaseTabsProps,
} from "nsh/base";
import { Icon, type IconName } from "./Icon";
import {
  backdropSurface,
  controlMotion,
  controlSize,
  fieldSurface,
  focusRing,
  popupEnter,
  popupExit,
  popupMotion,
  popupSurface,
  revealSpring,
  type ControlSize,
} from "./styles";

export type TabOption<T extends string = string> = {
  value: T;
  label: string;
  icon?: IconName;
  disabled?: boolean;
  testID?: string;
};

export type TabsProps<T extends string = string> = Omit<BaseTabsProps, "children" | "indicatorClass" | "indicatorStyle"> & {
  options: readonly TabOption<T>[];
  value: T;
  onChange: (event: { value: T }) => void;
  size?: ControlSize;
  variant?: "default" | "console";
};

/** Controlled segmented tabs with native sliding selection indicator. */
export function Tabs<T extends string>(props: TabsProps<T>) {
  const [own, rest] = split(props, ["class", "options", "value", "onChange", "size", "variant"]);
  const size = () => own.size ?? "sm";
  const isConsole = () => own.variant === "console";
  return (
    <BaseTabs
      {...rest}
      orientation="horizontal"
      class={`flex-row self-start gap-1 rounded-(--radius) p-1 ${isConsole() ? "bg-console-foreground/10" : "bg-muted"} ${own.class ?? ""}`}
      indicatorClass={`inset-y-1 rounded-sm ${isConsole() ? "bg-console-foreground/20" : "bg-card shadow-xs"}`}
    >
      <Each of={own.options} key={(opt) => opt.value}>
        {(opt) => (
          <BaseTab
            testID={opt().testID}
            selected={own.value === opt().value}
            disabled={opt().disabled}
            accessibilityLabel={opt().label}
            onPress={() => own.onChange({ value: opt().value })}
            class={`group flex-row items-center justify-center gap-1.5 rounded-sm active:opacity-80 disabled:opacity-45 ${
              isConsole() ? "hover:bg-console-foreground/10" : "hover:bg-accent/60"
            } ${focusRing} ${controlMotion} ${controlSize[size()]}`}
          >
            <If when={opt().icon}>
              {(icon) => (
                <Icon
                  name={icon()}
                  size={14}
                  tone={
                    isConsole()
                      ? own.value === opt().value
                        ? "console-foreground"
                        : "console-muted"
                      : own.value === opt().value
                        ? "foreground"
                        : "muted-foreground"
                  }
                />
              )}
            </If>
            <Text
              class={
                isConsole()
                  ? "font-medium text-console-muted group-selected:text-console-foreground"
                  : "font-medium text-muted-foreground group-selected:text-foreground"
              }
            >
              {opt().label}
            </Text>
          </BaseTab>
        )}
      </Each>
    </BaseTabs>
  );
}

export type SelectProps = Omit<
  BaseSelectProps,
  | "value"
  | "defaultValue"
  | "trigger"
  | "popupClass"
  | "popupStyle"
  | "popupStartingClass"
  | "popupStartingStyle"
  | "popupEndingClass"
  | "popupEndingStyle"
  | "backdropClass"
  | "backdropStyle"
  | "listClass"
  | "listStyle"
  | "itemClass"
  | "itemStyle"
  | "groupClass"
  | "groupStyle"
  | "searchClass"
  | "searchStyle"
> & {
  value: string | null;
  size?: ControlSize;
};

/** Controlled dropdown select wrapping `nsh/base` Select with themed popup and keyboard navigation. */
export function Select(props: SelectProps) {
  const [own, rest] = split(props, ["class", "size"]);
  const size = () => own.size ?? "md";
  const selected = computed(() => rest.items?.find((item) => item.value === rest.value));
  return (
    <BaseSelect
      {...rest}
      class={`min-w-0 ${own.class ?? ""}`}
      offset={4}
      margin={8}
      trigger={
        platform.idiom === "terminal" ? undefined : (
          <View
            class={`flex-row items-center justify-between gap-2 self-stretch ${fieldSurface} ${focusRing} ${controlMotion} ${controlSize[size()]} hover:bg-accent/60 active:opacity-80 aria-expanded:border-ring disabled:opacity-45`}
          >
            <Text class={`min-w-0 flex-1 truncate ${selected() ? "text-foreground" : "text-muted-foreground"}`}>
              {selected()?.title ?? rest.placeholder ?? ""}
            </Text>
            <Icon name="chevron-down" size={14} tone="muted-foreground" />
          </View>
        )
      }
      popupClass={`${popupSurface} ${popupMotion} max-h-72 p-1`}
      popupStartingClass={popupEnter}
      popupEndingClass={popupExit}
      backdropClass={backdropSurface}
      listClass="gap-0.5"
      itemClass="rounded-sm px-2.5 py-1.5 text-(length:--type-sm) text-popover-foreground focus:bg-accent focus:text-accent-foreground selected:font-semibold active:opacity-80 disabled:opacity-45"
      groupClass="px-2.5 pb-1 pt-2 text-(length:--type-xs) font-semibold text-muted-foreground"
      searchClass={`${fieldSurface} ${focusRing} ${controlSize.sm} mb-1 placeholder:text-muted-foreground`}
    />
  );
}

/** Animated disclosure panel wrapping `nsh/base` Collapsible. */
export function Collapsible(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  label: string;
  summary?: string;
  disabled?: boolean;
  testID?: string;
  class?: string;
  children?: JSX.Element;
}) {
  return (
    <BaseCollapsible
      open={props.open}
      reveal
      revealSpring={revealSpring}
      class={`overflow-hidden rounded-(--radius) border border-border bg-card ${props.class ?? ""}`}
      content={<View class="gap-3 border-t border-border p-3">{props.children}</View>}
    >
      <View
        testID={props.testID}
        role="button"
        accessibilityLabel={props.label}
        accessibilityState={{ expanded: props.open }}
        disabled={props.disabled}
        focusable={!props.disabled}
        onPress={() => {
          if (!props.disabled) props.onOpenChange(!props.open);
        }}
        class={`flex-row items-center justify-between gap-2 rounded-(--radius) px-3 py-2 hover:bg-accent/60 active:opacity-80 disabled:opacity-45 ${focusRing} ${controlMotion}`}
      >
        <View class="min-w-0 flex-1 flex-row items-center gap-2">
          <Text class="text-(length:--type-sm) font-semibold text-foreground">{props.label}</Text>
          <If when={props.summary}>
            <Text class="truncate text-(length:--type-xs) text-muted-foreground">{props.summary}</Text>
          </If>
        </View>
        <Icon
          name="chevron-down"
          size={15}
          tone="muted-foreground"
          class={`${controlMotion} ${props.open ? "rotate-180" : ""}`}
        />
      </View>
    </BaseCollapsible>
  );
}

export type ProgressProps = Omit<BaseProgressProps, "trackClass" | "trackStyle" | "indicatorClass" | "indicatorStyle"> & {
  tone?: "primary" | "warning" | "success" | "destructive";
};

const progressFill = {
  primary: "bg-primary",
  warning: "bg-warning",
  success: "bg-success",
  destructive: "bg-destructive",
} as const;

/** Native progress track with semantic tone and reduced-motion-safe indeterminate pulse. */
export function Progress(props: ProgressProps) {
  const [own, rest] = split(props, ["class", "tone", "indeterminate", "children"]);
  const indeterminate = computed(() => own.indeterminate ?? rest.value === undefined);
  return (
    <BaseProgress
      {...rest}
      indeterminate={indeterminate()}
      class={`gap-1 ${own.class ?? ""}`}
      trackClass="h-2 overflow-hidden rounded-full bg-muted"
      indicatorClass={`h-full rounded-full ${progressFill[own.tone ?? "primary"]} ${indeterminate() ? "w-1/3 motion-safe:animate-pulse" : ""}`}
    >
      {own.children}
    </BaseProgress>
  );
}

