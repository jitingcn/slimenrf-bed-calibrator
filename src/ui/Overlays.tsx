import { computed, platform, reduceMotion, split, Text, View, type JSX } from "nsh";
import {
  Dialog as BaseDialog,
  Sheet as BaseSheet,
  Toast as BaseToast,
  ToastStack as BaseToastStack,
  Tooltip as BaseTooltip,
  type DialogProps as BaseDialogProps,
  type SheetProps as BaseSheetProps,
  type ToastProps as BaseToastProps,
  type ToastStackProps as BaseToastStackProps,
  type TooltipProps as BaseTooltipProps,
} from "nsh/base";
import { Icon, type IconName, type IconTone } from "./Icon";
import { backdropSurface, popupExit, popupMotion, popupSurface } from "./styles";

export { AlertDialog } from "nsh/base";
export type { AlertDialogAction, AlertDialogOptions, AlertDialogResult } from "nsh/base";

export type DialogProps = Omit<BaseDialogProps, "backdropClass" | "backdropStyle"> & {
  title: string;
  description?: string;
  footer?: JSX.Element;
};

/** Titled modal dialog wrapping `nsh/base` Dialog with focus restore and native dismissal. */
export function Dialog(props: DialogProps) {
  const [own, rest] = split(props, ["open", "title", "description", "footer", "class", "animation", "children"]);
  const isOpen = computed(() => own.open !== false);
  return (
    <BaseDialog
      {...rest}
      open={isOpen()}
      accessibilityLabel={own.title}
      accessibilityDescription={own.description}
      backdropClass={platform.desktop ? "bg-scrim/30" : backdropSurface}
      animation={reduceMotion() ? "none" : (own.animation ?? "fade")}
      class={`m-auto w-[92%] max-w-lg gap-4 rounded-(--radius-lg) p-5 ${popupSurface} ${own.class ?? ""}`}
    >
      <View class="gap-1">
        <Text role="header" class="text-(length:--type-lg) font-semibold text-popover-foreground">
          {own.title}
        </Text>
        <If when={own.description}>
          <Text class="text-(length:--type-sm) text-muted-foreground">{own.description}</Text>
        </If>
      </View>
      <View class="gap-3">{own.children}</View>
      <If when={own.footer}>
        <View class="flex-row flex-wrap items-center justify-end gap-2 border-t border-border pt-3">
          {own.footer}
        </View>
      </If>
    </BaseDialog>
  );
}

export type SheetProps = Omit<BaseSheetProps, "backdropClass" | "backdropStyle" | "popupStyle">;

/** Edge-docked drawer sheet wrapping `nsh/base` Sheet for narrow-viewport panels. */
export function Sheet(props: SheetProps) {
  const [own, rest] = split(props, ["popupClass", "side", "children"]);
  const side = () => own.side ?? "left";
  const sideFrame = () =>
    side() === "left"
      ? "h-full w-80 max-w-[88%] border-r border-border bg-sidebar shadow-lg"
      : side() === "right"
        ? "h-full w-80 max-w-[88%] border-l border-border bg-sidebar shadow-lg"
        : "w-full rounded-t-(--radius-lg) border-t border-border bg-card shadow-lg";
  return (
    <BaseSheet
      {...rest}
      side={side()}
      backdropClass={backdropSurface}
      popupClass={`${sideFrame()} ${own.popupClass ?? ""}`}
    >
      {own.children}
    </BaseSheet>
  );
}

export type TooltipProps = Omit<BaseTooltipProps, "startingClass" | "startingStyle" | "endingClass" | "endingStyle"> & {
  label?: string;
};

/** Hover/focus tooltip for icon buttons and terse abbreviations. */
export function Tooltip(props: TooltipProps) {
  const [own, rest] = split(props, ["class", "label", "children"]);
  return (
    <BaseTooltip
      {...rest}
      class={`${popupSurface} ${popupMotion} max-w-xs px-2.5 py-1 ${own.class ?? ""}`}
      startingClass="opacity-0"
      endingClass="opacity-0 duration-100 ease-in motion-reduce:duration-0"
    >
      <If when={own.label !== undefined}>
        <Text class="text-(length:--type-xs) text-popover-foreground">{own.label}</Text>
      </If>
      {own.children}
    </BaseTooltip>
  );
}

export type ToastStackProps = BaseToastStackProps;

/** Container managing transient corner notifications. */
export function ToastStack(props: ToastStackProps) {
  const [own, rest] = split(props, ["class", "placement", "children"]);
  return (
    <BaseToastStack
      {...rest}
      placement={own.placement ?? "bottomRight"}
      class={`w-full max-w-sm ${own.class ?? ""}`}
    >
      {own.children}
    </BaseToastStack>
  );
}

export type ToastTone = "info" | "success" | "warning" | "danger";

const toastMeta: Record<ToastTone, { icon: IconName; tone: IconTone; border: string }> = {
  info: { icon: "info", tone: "info", border: "border-info/35" },
  success: { icon: "check-circle", tone: "success", border: "border-success/35" },
  warning: { icon: "alert-triangle", tone: "warning", border: "border-warning/35" },
  danger: { icon: "alert-circle", tone: "danger-text", border: "border-destructive/45" },
};

export type ToastProps = Omit<BaseToastProps, "startingClass" | "endingClass" | "swipingClass"> & {
  title: string;
  description?: string;
  tone?: ToastTone;
};

/** Single non-blocking notification card inside a `ToastStack`. */
export function Toast(props: ToastProps) {
  const [own, rest] = split(props, ["class", "title", "description", "tone", "accessibilityLabel", "children"]);
  const meta = () => toastMeta[own.tone ?? "info"];
  return (
    <BaseToast
      {...rest}
      accessibilityLabel={own.accessibilityLabel ?? (own.description ? `${own.title}. ${own.description}` : own.title)}
      class={`${popupSurface} ${popupMotion} flex-row items-start gap-2.5 px-3.5 py-3 ${meta().border} ${own.class ?? ""}`}
      startingClass="opacity-0 motion-safe:translate-y-2"
      endingClass={popupExit}
      swipingClass="transition-none"
    >
      <Icon name={meta().icon} size={16} tone={meta().tone} class="mt-0.5" />
      <View class="min-w-0 flex-1 gap-0.5">
        <Text class="text-(length:--type-sm) font-semibold text-popover-foreground">{own.title}</Text>
        <If when={own.description}>
          <Text class="text-(length:--type-xs) text-muted-foreground">{own.description}</Text>
        </If>
        {own.children}
      </View>
    </BaseToast>
  );
}

