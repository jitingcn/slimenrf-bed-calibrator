import { split, Text } from "nsh";
import { Button as BaseButton, type ButtonProps as BaseButtonProps } from "nsh/base";
import { Icon, type IconName, type IconTone } from "./Icon";
import { controlMotion, controlSize, focusRing, iconSize, pressScale, squareControlSize, type ControlSize } from "./styles";

export type ButtonVariant = "primary" | "secondary" | "outline" | "ghost" | "danger" | "danger-soft" | "console";

const variants = {
  primary: {
    class: "bg-primary text-primary-foreground hover:opacity-92 active:opacity-84",
    tone: "primary-foreground",
  },
  secondary: {
    class: "bg-secondary text-secondary-foreground hover:bg-accent hover:text-accent-foreground active:opacity-80",
    tone: "secondary-foreground",
  },
  outline: {
    class: "border border-border bg-card text-card-foreground hover:bg-accent hover:text-accent-foreground active:opacity-80",
    tone: "foreground",
  },
  ghost: {
    class: "text-foreground hover:bg-accent hover:text-accent-foreground active:opacity-80",
    tone: "foreground",
  },
  danger: {
    class: "bg-destructive text-destructive-foreground hover:opacity-92 active:opacity-84",
    tone: "destructive-foreground",
  },
  "danger-soft": {
    class: "border border-destructive/30 bg-danger-soft text-danger-text hover:bg-destructive/15 active:opacity-80",
    tone: "danger-text",
  },
  console: {
    class: "text-console-foreground/85 hover:bg-console-foreground/12 hover:text-console-foreground active:opacity-80",
    tone: "console-foreground",
  },
} satisfies Record<ButtonVariant, { class: string; tone: IconTone }>;

const baseClass = `flex-row items-center justify-center gap-2 rounded-(--radius) font-medium ${focusRing} ${controlMotion} ${pressScale} disabled:opacity-55 aria-busy:opacity-75`;

export type ButtonProps = BaseButtonProps & {
  variant?: ButtonVariant;
  size?: ControlSize;
  label?: string;
  icon?: IconName;
};

/** Styled command button wrapping `nsh/base` Button with token states and tactile motion. */
export function Button(props: ButtonProps) {
  const [own, rest] = split(props, [
    "variant",
    "size",
    "class",
    "label",
    "icon",
    "children",
    "disabled",
    "busy",
    "accessibilityLabel",
  ]);
  const variant = () => variants[own.variant ?? "secondary"];
  const size = () => own.size ?? "md";
  return (
    <BaseButton
      {...rest}
      busy={own.busy}
      disabled={own.disabled || own.busy}
      accessibilityLabel={own.accessibilityLabel ?? own.label}
      class={`${baseClass} ${controlSize[size()]} ${variant().class} ${own.class ?? ""}`}
    >
      <If when={own.busy || own.icon}>
        <Icon
          name={own.busy ? "loader" : own.icon!}
          size={iconSize[size()]}
          tone={variant().tone}
          class={own.busy ? "motion-safe:animate-spin" : undefined}
        />
      </If>
      <If when={own.label !== undefined}>
        <Text style={{ textAlignVertical: "center" }} class="min-w-0 shrink leading-tight">
          {own.label}
        </Text>
      </If>
      {own.children}
    </BaseButton>
  );
}

export type IconButtonProps = Omit<ButtonProps, "children" | "label" | "icon" | "accessibilityLabel"> & {
  icon: IconName;
  accessibilityLabel: string;
};

/** Square icon-only command button with a mandatory accessible name. */
export function IconButton(props: IconButtonProps) {
  const [own, rest] = split(props, ["variant", "size", "class", "icon", "disabled", "busy"]);
  const variant = () => variants[own.variant ?? "ghost"];
  const size = () => own.size ?? "md";
  return (
    <BaseButton
      {...rest}
      busy={own.busy}
      disabled={own.disabled || own.busy}
      class={`${baseClass} ${squareControlSize[size()]} ${variant().class} ${own.class ?? ""}`}
    >
      <Icon
        name={own.busy ? "loader" : own.icon}
        size={iconSize[size()]}
        tone={variant().tone}
        class={own.busy ? "motion-safe:animate-spin" : undefined}
      />
    </BaseButton>
  );
}

