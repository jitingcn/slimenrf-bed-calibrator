import { Text, View } from "nsh";
import { Icon, type IconName, type IconTone } from "./Icon";

export type BadgeTone = "neutral" | "info" | "success" | "warning" | "danger";

const badgeStyles: Record<BadgeTone, { box: string; text: string; iconTone: IconTone }> = {
  neutral: { box: "bg-muted border-border", text: "text-muted-foreground", iconTone: "muted-foreground" },
  info: { box: "bg-info-soft border-info/25", text: "text-info", iconTone: "info" },
  success: { box: "bg-success-soft border-success/25", text: "text-success", iconTone: "success" },
  warning: { box: "bg-warning-soft border-warning/25", text: "text-warning", iconTone: "warning" },
  danger: { box: "bg-danger-soft border-destructive/30", text: "text-danger-text", iconTone: "danger-text" },
};

/** Compact semantic status chip carrying icon plus text so color never acts alone. */
export function Badge(props: {
  label: string;
  tone?: BadgeTone;
  icon?: IconName;
  testID?: string;
  class?: string;
}) {
  const style = () => badgeStyles[props.tone ?? "neutral"];
  return (
    <View
      testID={props.testID}
      class={`min-h-6 flex-row items-center gap-1.5 rounded-(--radius) border px-2 py-0.5 ${style().box} ${props.class ?? ""}`}
    >
      <If when={props.icon}>
        {(name) => <Icon name={name()} size={12} tone={style().iconTone} />}
      </If>
      <Text
        style={{ numberOfLines: 1, textAlignVertical: "center" }}
        class={`truncate text-(length:--type-xs) font-semibold leading-tight ${style().text}`}
      >
        {props.label}
      </Text>
    </View>
  );
}

