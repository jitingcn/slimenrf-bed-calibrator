import { type JSX, Text, View } from "nsh";

/** Labeled field container with persistent label, control slot, and inline help or error. */
export function Field(props: {
  label: string;
  help?: string | null;
  error?: string | null;
  class?: string;
  children: JSX.Element;
}) {
  const message = () => props.error || props.help;
  return (
    <View class={`gap-1.5 ${props.class ?? ""}`}>
      <Text class="text-(length:--type-xs) font-semibold text-muted-foreground">{props.label}</Text>
      {props.children}
      <If when={message()}>
        <Text class={`text-(length:--type-xs) ${props.error ? "text-danger-text" : "text-muted-foreground"}`}>
          {message()}
        </Text>
      </If>
    </View>
  );
}

/** Hairline horizontal or vertical separator owned by the boundary parent. */
export function Separator(props: { orientation?: "horizontal" | "vertical"; class?: string }) {
  return (
    <View
      class={`${props.orientation === "vertical" ? "w-px self-stretch" : "h-px w-full"} bg-border ${props.class ?? ""}`}
    />
  );
}

