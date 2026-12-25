import { computed, platform, split, Text, View } from "nsh";
import {
  Checkbox as BaseCheckbox,
  Input as BaseInput,
  NumberInput as BaseNumberInput,
  Switch as BaseSwitch,
  type CheckboxProps as BaseCheckboxProps,
  type InputProps as BaseInputProps,
  type NumberInputProps as BaseNumberInputProps,
  type SwitchProps as BaseSwitchProps,
} from "nsh/base";
import { Icon } from "./Icon";
import { controlMotion, controlSize, fieldSurface, focusRing, iconSize, type ControlSize } from "./styles";

const choiceClass = `flex-row items-center gap-2 self-start rounded-(--radius) text-foreground hover:bg-accent/70 active:opacity-80 disabled:opacity-45 ${focusRing} ${controlMotion}`;

export type InputProps = BaseInputProps & { size?: ControlSize };

/** Single-line or multi-line text input styled from theme tokens. */
export function Input(props: InputProps) {
  const [own, rest] = split(props, ["class", "size", "autoCorrect"]);
  return (
    <BaseInput
      {...rest}
      autoCorrect={own.autoCorrect ?? false}
      class={`${fieldSurface} ${controlSize[own.size ?? "md"]} ${focusRing} disabled:opacity-50 placeholder:text-muted-foreground caret-ring ${own.class ?? ""}`}
    />
  );
}

export type NumberInputProps = Omit<
  BaseNumberInputProps,
  | "inputClass"
  | "inputStyle"
  | "decrementButton"
  | "decrementButtonClass"
  | "decrementButtonStyle"
  | "incrementButton"
  | "incrementButtonClass"
  | "incrementButtonStyle"
  | "controlsRight"
  | "controlsClass"
  | "controlsStyle"
> & {
  size?: ControlSize;
  unit?: string;
};

const stepBtn = `items-center justify-center self-stretch rounded-sm ${focusRing} hover:bg-accent active:opacity-75 disabled:opacity-50 ${controlMotion}`;
const stepWidths = { sm: "w-7", md: "w-8", lg: "w-9" } satisfies Record<ControlSize, string>;
const numberInputHeights = {
  sm: "min-h-7 px-1 py-1 text-(length:--type-xs) pointer-coarse:min-h-10",
  md: "min-h-8 px-1.5 py-1.5 text-(length:--type-sm) pointer-coarse:min-h-11",
  lg: "min-h-10 px-2 py-2 text-(length:--type-base) pointer-coarse:min-h-12",
} satisfies Record<ControlSize, string>;

/** Stepper numeric input with tabular figures and optional trailing unit label. */
export function NumberInput(props: NumberInputProps) {
  const [own, rest] = split(props, ["class", "size", "unit"]);
  const size = () => own.size ?? "md";
  const stepClass = computed(() => `${stepBtn} ${stepWidths[size()]} pointer-coarse:min-w-10`);
  return (
    <View class={`flex-row items-center ${fieldSurface} focus-within:ring-2 focus-within:ring-ring ${own.class ?? ""}`}>
      <BaseNumberInput
        {...rest}
        class="min-w-0 flex-1 flex-row items-center"
        inputClass={`min-w-10 flex-1 text-center font-mono tabular-nums text-foreground placeholder:text-muted-foreground disabled:opacity-55 ${numberInputHeights[size()]}`}
        decrementButtonClass={stepClass()}
        incrementButtonClass={stepClass()}
        decrementButton={platform.idiom === "terminal" ? undefined : <Icon name="minus" size={iconSize[size()]} tone="foreground" />}
        incrementButton={platform.idiom === "terminal" ? undefined : <Icon name="plus" size={iconSize[size()]} tone="foreground" />}
      />
      <If when={own.unit}>
        <Text class="pr-2.5 font-mono text-(length:--type-xs) text-muted-foreground">{own.unit}</Text>
      </If>
    </View>
  );
}

export type SwitchProps = Omit<BaseSwitchProps, "trackClass" | "trackStyle" | "thumbClass" | "thumbStyle"> & {
  label?: string;
  size?: ControlSize;
};

/** Controlled toggle switch with animated track and thumb parts. */
export function Switch(props: SwitchProps) {
  const [own, rest] = split(props, ["class", "label", "size", "children", "accessibilityLabel"]);
  return (
    <BaseSwitch
      {...rest}
      accessibilityLabel={own.accessibilityLabel ?? own.label}
      class={`${choiceClass} ${controlSize[own.size ?? "md"]} ${own.class ?? ""}`}
      trackClass={`w-10 shrink-0 rounded-full border border-input bg-muted p-0.5 ${controlMotion} checked:border-primary checked:bg-primary active:opacity-80`}
      thumbClass={`size-4 self-start rounded-full bg-muted-foreground checked:bg-primary-foreground checked:translate-x-4 ${controlMotion}`}
    >
      <If when={own.label !== undefined}>
        <Text class="min-w-0 shrink text-(length:--type-sm) text-foreground">{own.label}</Text>
      </If>
      {own.children}
    </BaseSwitch>
  );
}

export type CheckboxProps = Omit<BaseCheckboxProps, "indicator" | "indicatorClass" | "indicatorStyle"> & {
  label?: string;
  size?: ControlSize;
};

/** Controlled checkbox with SVG checkmark indicator. */
export function Checkbox(props: CheckboxProps) {
  const [own, rest] = split(props, ["class", "label", "size", "children", "accessibilityLabel"]);
  return (
    <BaseCheckbox
      {...rest}
      accessibilityLabel={own.accessibilityLabel ?? own.label}
      class={`${choiceClass} ${controlSize[own.size ?? "md"]} ${own.class ?? ""}`}
      indicatorClass={`size-4.5 shrink-0 items-center justify-center rounded-sm border border-input bg-card checked:border-primary checked:bg-primary indeterminate:border-primary indeterminate:bg-primary ${rest.invalid ? "border-destructive" : ""} ${controlMotion}`}
      indicator={
        <If when={rest.checked || rest.indeterminate}>
          <Icon name={rest.indeterminate ? "minus" : "check"} size={12} tone="primary-foreground" />
        </If>
      }
    >
      <If when={own.label !== undefined}>
        <Text class="min-w-0 shrink text-(length:--type-sm) text-foreground">{own.label}</Text>
      </If>
      {own.children}
    </BaseCheckbox>
  );
}

