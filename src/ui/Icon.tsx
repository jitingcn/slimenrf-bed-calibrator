import { Image, token } from "nsh";

const paths = {
  "activity": "M3 12h4l3-7 4 14 3-7h4",
  "alert-circle": "M12 8v4m0 4h.01M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0Z",
  "alert-triangle": "M10.3 4.1 2.5 17.6A2 2 0 0 0 4.2 21h15.6a2 2 0 0 0 1.7-3.4L13.7 4.1a2 2 0 0 0-3.4 0ZM12 9v4m0 4h.01",
  "check": "m5 12 4 4L19 6",
  "check-circle": "M22 11.08V12a10 10 0 1 1-5.93-9.14M22 4 12 14.01l-3-3",
  "chevron-down": "m6 9 6 6 6-6",
  "chevron-right": "m9 6 6 6-6 6",
  "clock": "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0Zm-10-5v5l3 2",
  "close": "m6 6 12 12M18 6 6 18",
  "copy": "M9 9h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2V11a2 2 0 0 1 2-2ZM5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1",
  "cpu": "M6 6h12v12H6ZM9 9h6v6H9ZM9 2v4m6-4v4M9 18v4m6-4v4M2 9h4m-4 6h4m12-6h4m-4 6h4",
  "eraser": "m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21M22 21H7M5 11l9 9",
  "eye": "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Zm10 3a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z",
  "eye-off": "M10.7 5.1A10.7 10.7 0 0 1 22 12c0 .2 0 .5-.1.7a10.7 10.7 0 0 1-1.4 2.5M14.1 14.2a3 3 0 0 1-4.2-4.2M17.5 17.5A10.8 10.8 0 0 1 2 12.3a10.8 10.8 0 0 1 4.5-5.1M2 2l20 20",
  "file-spreadsheet": "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7ZM14 2v4a2 2 0 0 0 2 2h4M8 13h2m4 0h2m-8 4h2m4 0h2",
  "flame": "M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.4-.5-2-1-3-1.1-2.1-.2-4.1 2-5 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.2.4-2.3 1-3a2.5 2.5 0 0 0 2.5 2.5Z",
  "folder": "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
  "globe": "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM2 12h20M12 2c2.8 3.2 4 6.6 4 10s-1.2 6.8-4 10c-2.8-3.2-4-6.6-4-10s1.2-6.8 4-10Z",
  "info": "M12 11v5m0-8h.01M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0Z",
  "layers": "m12 2 10 5-10 5L2 7l10-5ZM2 17l10 5 10-5M2 12l10 5 10-5",
  "loader": "M21 12a9 9 0 1 1-9-9",
  "menu": "M4 6h16M4 12h16M4 18h16",
  "minus": "M5 12h14",
  "monitor": "M3 4h18a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1Zm5 16h8m-4-3v3",
  "moon": "M20.9 13.3A9 9 0 0 1 10.7 3.1a9 9 0 1 0 10.2 10.2Z",
  "pause": "M9 5H6v14h3Zm9 0h-3v14h3Z",
  "pencil": "M17 3a2.8 2.8 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z",
  "play": "m8 5 12 7-12 7Z",
  "plug-zap": "m13 2-2 2.5h3L12 7m0 15v-5M9 8V2m6 6V2m3 6v4a6 6 0 0 1-12 0V8Z",
  "plus": "M12 5v14M5 12h14",
  "printer": "M6 9V2h12v7M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2M6 14h12v8H6Z",
  "radar": "M19.1 4.9A10 10 0 1 0 22 12M16.2 7.8a6 6 0 1 0 1.8 4.2M12 12l7.1-7.1M13 12a1 1 0 1 1-2 0 1 1 0 0 1 2 0Z",
  "radio": "M12 12h.01M8.5 8.5a5 5 0 0 0 0 7m7-7a5 5 0 0 1 0 7M5.6 5.6a9 9 0 0 0 0 12.8m12.8-12.8a9 9 0 0 1 0 12.8",
  "refresh-cw": "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8m0-5v5h-5m5 4a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16m0 5v-5h5",
  "save": "M15.5 21v-7h-7v7M17 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V7ZM7 3v5h8",
  "search": "M17 11A6 6 0 1 1 5 11a6 6 0 0 1 12 0Zm-1.7 4.3L21 21",
  "settings": "M12.2 2h-.4a2 2 0 0 0-2 2v.2a2 2 0 0 1-1 1.7l-.4.3a2 2 0 0 1-2 0l-.2-.1a2 2 0 0 0-2.7.7l-.2.4a2 2 0 0 0 .7 2.7l.2.1a2 2 0 0 1 1 1.7v.5a2 2 0 0 1-1 1.7l-.2.1a2 2 0 0 0-.7 2.7l.2.4a2 2 0 0 0 2.7.7l.2-.1a2 2 0 0 1 2 0l.4.3a2 2 0 0 1 1 1.7V20a2 2 0 0 0 2 2h.4a2 2 0 0 0 2-2v-.2a2 2 0 0 1 1-1.7l.4-.3a2 2 0 0 1 2 0l.2.1a2 2 0 0 0 2.7-.7l.2-.4a2 2 0 0 0-.7-2.7l-.2-.1a2 2 0 0 1-1-1.7v-.5a2 2 0 0 1 1-1.7l.2-.1a2 2 0 0 0 .7-2.7l-.2-.4a2 2 0 0 0-2.7-.7l-.2.1a2 2 0 0 1-2 0l-.4-.3a2 2 0 0 1-1-1.7V4a2 2 0 0 0-2-2ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z",
  "shield-check": "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Zm-3-10 2 2 4-4",
  "sliders": "M4 7h6m4 0h6M4 17h10m4 0h2M10 4v6m4 4v6m0-16v6m4 4v6",
  "square": "M6 6h12v12H6Z",
  "sun": "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm0-14v2m0 16v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M2 12h2m16 0h2M6.3 17.7l-1.4 1.4M19.1 4.9l-1.4 1.4",
  "terminal": "m4 17 6-6-6-6m8 14h8",
  "thermometer": "M14 14.8V5a2 2 0 0 0-4 0v9.8a4 4 0 1 0 4 0Z",
  "trash": "M3 6h18m-2 0v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2m-6 5v6m4-6v6",
  "trending-up": "m22 7-8.5 8.5-5-5L2 17m14-10h6v6",
  "usb": "M11 7a1 1 0 1 1-2 0 1 1 0 0 1 2 0ZM5 20a1 1 0 1 1-2 0 1 1 0 0 1 2 0ZM4.7 19.3 19 5m2-2-3 1 2 2 1-3ZM9.3 7.7 5 12l2 5m3-3 5 2 3.5-3.5M18 12l1-1 1 1-1 1Z",
  "wifi": "M5 13a10 10 0 0 1 14 0M8.5 16.5a5 5 0 0 1 7 0M12 20h.01",
} as const satisfies Record<string, string>;

export type IconName = keyof typeof paths;

export type IconTone =
  | "foreground"
  | "muted-foreground"
  | "primary"
  | "primary-foreground"
  | "secondary-foreground"
  | "accent-foreground"
  | "destructive"
  | "destructive-foreground"
  | "danger-text"
  | "info"
  | "success"
  | "warning"
  | "console-foreground"
  | "console-muted";

function buildSvgUri(pathData: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${pathData}"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const iconUris = new Map(Object.entries(paths).map(([name, d]) => [name, buildSvgUri(d)]));

/** Token-tinted SVG icon from one unified 24pt stroke family. */
export function Icon(props: {
  name: IconName;
  size?: number;
  tone?: IconTone;
  accessibilityLabel?: string;
  class?: string;
}) {
  return (
    <Image
      src={iconUris.get(props.name)!}
      class={`shrink-0 ${props.class ?? ""}`}
      style={{
        width: props.size ?? 16,
        height: props.size ?? 16,
        tintColor: token(props.tone ?? "foreground"),
      }}
      accessible={props.accessibilityLabel !== undefined}
      accessibilityLabel={props.accessibilityLabel}
      role="image"
    />
  );
}

