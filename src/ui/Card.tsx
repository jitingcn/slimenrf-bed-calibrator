import { split, Text, View, type TextProps, type ViewProps } from "nsh";
import { Button as BaseButton, type ButtonProps as BaseButtonProps } from "nsh/base";
import { controlMotion, focusRing, pressScale } from "./styles";

/** Flat tonal surface card with hairline border and theme radius. */
export function Card(props: ViewProps) {
  const [own, rest] = split(props, ["class", "children"]);
  return (
    <View
      {...rest}
      class={`gap-3 rounded-(--radius-lg) border border-border bg-card p-4 text-card-foreground ${own.class ?? ""}`}
    >
      {own.children}
    </View>
  );
}

export function CardHeader(props: ViewProps) {
  const [own, rest] = split(props, ["class", "children"]);
  return <View {...rest} class={`gap-1 ${own.class ?? ""}`}>{own.children}</View>;
}

export function CardTitle(props: TextProps) {
  const [own, rest] = split(props, ["class", "children"]);
  return (
    <Text {...rest} role="header" class={`text-(length:--type-base) font-semibold text-card-foreground ${own.class ?? ""}`}>
      {own.children}
    </Text>
  );
}

export function CardDescription(props: TextProps) {
  const [own, rest] = split(props, ["class", "children"]);
  return <Text {...rest} class={`text-(length:--type-xs) text-muted-foreground ${own.class ?? ""}`}>{own.children}</Text>;
}

/** Structured empty state explaining what is missing and the next action. */
export function EmptyState(props: {
  title: string;
  description?: string;
  class?: string;
  action?: ViewProps["children"];
}) {
  return (
    <View class={`items-center justify-center gap-2 rounded-(--radius) border border-border bg-muted/40 p-6 ${props.class ?? ""}`}>
      <Text class="text-(length:--type-sm) font-semibold text-foreground">{props.title}</Text>
      <If when={props.description}>
        <Text class="text-center text-(length:--type-xs) text-muted-foreground">{props.description}</Text>
      </If>
      <If when={props.action}>
        <View class="pt-1">{props.action}</View>
      </If>
    </View>
  );
}

export type SelectableCardProps = Omit<BaseButtonProps, "children"> & {
  selected?: boolean;
  danger?: boolean;
  children?: ViewProps["children"];
};

/** Interactive card button built on `nsh/base` Button with pressed, hover, focus, and selected states. */
export function SelectableCard(props: SelectableCardProps) {
  const [own, rest] = split(props, ["selected", "danger", "class", "children"]);
  const toneClass = () => {
    if (own.selected === false) {
      return "border-border bg-muted/40 opacity-65 hover:opacity-85";
    }
    if (own.danger) {
      return "border-destructive/50 bg-danger-soft/50 hover:border-destructive";
    }
    return "border-border bg-background hover:border-ring hover:bg-accent/35";
  };
  return (
    <BaseButton
      {...rest}
      accessibilityState={{ selected: own.selected, disabled: rest.disabled }}
      class={`items-stretch gap-2 rounded-(--radius) border p-3 text-left active:opacity-85 disabled:opacity-65 ${focusRing} ${controlMotion} ${pressScale} ${toneClass()} ${own.class ?? ""}`}
    >
      {own.children}
    </BaseButton>
  );
}

