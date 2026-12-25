export type ControlSize = "sm" | "md" | "lg";

export const controlSize = {
  sm: "min-h-7 px-2.5 py-1 text-(length:--type-xs) pointer-coarse:min-h-10",
  md: "min-h-8 px-3 py-1.5 text-(length:--type-sm) pointer-coarse:min-h-11",
  lg: "min-h-10 px-4 py-2 text-(length:--type-base) pointer-coarse:min-h-12",
} satisfies Record<ControlSize, string>;

export const squareControlSize = {
  sm: "size-7 pointer-coarse:size-10",
  md: "size-8 pointer-coarse:size-11",
  lg: "size-10 pointer-coarse:size-12",
} satisfies Record<ControlSize, string>;

export const iconSize = { sm: 14, md: 16, lg: 18 } satisfies Record<ControlSize, number>;

export const focusRing = "focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-1 focus-visible:ring-offset-background";
export const controlMotion = "transition-[color,background-color,border-color,opacity,transform] duration-150 ease-out motion-reduce:transition-none";
export const pressScale = "motion-safe:active:scale-(--press-scale)";
export const revealSpring = { damping: 24, stiffness: 280 };

export const fieldSurface = "rounded-(--radius) border border-input bg-card text-foreground aria-invalid:border-destructive";
export const popupSurface = "rounded-(--radius) border border-border bg-popover font-sans text-popover-foreground shadow-lg";
export const backdropSurface = "bg-scrim/50";
export const popupMotion = "transition-[opacity,transform] duration-180 ease-out motion-reduce:duration-0";
export const popupEnter = "opacity-0 motion-safe:scale-95 motion-safe:-translate-y-1";
export const popupExit = "opacity-0 motion-safe:scale-95 duration-120 ease-in motion-reduce:duration-0";

