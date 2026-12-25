import { computed, reduceMotion, signal, Text, View } from "nsh";
import { Area, Grid, Line, Plot, PlotAxis } from "nsh/base/plot";

import { snapshot } from "../store/appStore";
import { formatDuration, tr } from "../store/i18n";
import { Card, CardDescription, CardHeader, CardTitle, EmptyState, focusRing, revealSpring } from "../ui";

interface LegendSwatchProps {
  colorClass: string;
  label: string;
}

function LegendSwatch(props: LegendSwatchProps) {
  return (
    <View class="flex-row items-center gap-1.5">
      <View class={`h-2 w-4 rounded-full ${props.colorClass}`} />
      <Text class="text-(length:--type-xs) text-muted-foreground">{props.label}</Text>
    </View>
  );
}

export function ThermalChart(props: { narrow?: boolean }) {
  const hoveredIndex = signal<number | null>(null);
  const points = computed(() => snapshot().chart);

  const yDomain = computed<[number, number]>(() => {
    const rows = points();
    if (rows.length === 0) return [15, 65];
    let lo = Infinity;
    let hi = -Infinity;
    for (const row of rows) {
      lo = Math.min(lo, row.trackerMinC, row.targetTempC, row.bedTargetC);
      hi = Math.max(hi, row.trackerMaxC, row.targetTempC, row.bedTargetC);
      if (row.bedActualC !== null) {
        lo = Math.min(lo, row.bedActualC);
        hi = Math.max(hi, row.bedActualC);
      }
    }
    const minVal = Math.max(0, Math.floor((lo - 2) / 5) * 5);
    const maxVal = Math.ceil((hi + 3) / 5) * 5;
    return [minVal, Math.max(minVal + 10, maxVal)];
  });

  const hoverSummary = computed(() => {
    const idx = hoveredIndex();
    const rows = points();
    if (idx === null || idx < 0 || idx >= rows.length) return null;
    const p = rows[idx];
    return tr("chart.hover", {
      time: formatDuration(p.elapsedS),
      mean: p.trackerMeanC.toFixed(1),
      min: p.trackerMinC.toFixed(1),
      max: p.trackerMaxC.toFixed(1),
      target: p.targetTempC.toFixed(1),
      bed: p.bedActualC !== null ? p.bedActualC.toFixed(1) : "--",
      cmd: p.bedTargetC.toFixed(0),
    });
  });

  return (
    <Card class="min-h-0 flex-1 overflow-hidden">
      <CardHeader class="flex-row flex-wrap items-center justify-between gap-2">
        <View class="min-w-0 flex-1 gap-0.5">
          <CardTitle>{tr("chart.title")}</CardTitle>
          <CardDescription>
            {hoverSummary() ?? tr("chart.subtitle")}
          </CardDescription>
        </View>

        <View class="flex-row flex-wrap items-center gap-3">
          <LegendSwatch colorClass="bg-chart-1" label={tr("chart.legend.tracker")} />
          <LegendSwatch colorClass="bg-chart-2" label={tr("chart.legend.target")} />
          <LegendSwatch colorClass="bg-chart-3" label={tr("chart.legend.bedActual")} />
          <LegendSwatch colorClass="bg-chart-4" label={tr("chart.legend.bedTarget")} />
        </View>
      </CardHeader>

      <If
        when={points().length >= 2}
        else={
          <EmptyState
            title={tr("chart.emptyTitle")}
            description={tr("chart.emptyDesc")}
            class="flex-1"
          />
        }
      >
        <View class="min-h-0 flex-1">
          <Plot
            data={points()}
            x="elapsedS"
            y="trackerMeanC"
            xScale={{ type: "linear" }}
            yScale={{ type: "linear", domain: yDomain() }}
            motion={
              reduceMotion()
                ? null
                : { enter: { duration: 150 }, exit: { duration: 120 }, pointer: revealSpring }
            }
            accessibilityLabel={tr("chart.title")}
            onHoverChange={({ index }) => hoveredIndex.set(index)}
            crossLineClass="w-px h-full bg-border"
            dotClass="size-2.5 rounded-full border-2 border-background bg-chart-1"
            class={`mb-6 ml-11 mr-2 mt-1 flex-1 rounded-sm ${focusRing}`}
          >
            <Grid ticks={props.narrow ? 3 : 5} class="stroke-border" />
            <Area
              y1="trackerMaxC"
              y0="trackerMinC"
              curve="linear"
              class="fill-chart-1/20"
              hoverDotClass="hidden"
            />
            <Line
              y="bedTargetC"
              curve="stepAfter"
              class="stroke-chart-4 stroke-1.5"
              hoverDotClass="size-2 rounded-full border border-background bg-chart-4"
            />
            <Line
              y={(d) => d.bedActualC ?? Number.NaN}
              curve="linear"
              class="stroke-chart-3 stroke-1.5"
              hoverDotClass="size-2 rounded-full border border-background bg-chart-3"
            />
            <Line
              y="targetTempC"
              curve="linear"
              class="stroke-chart-2 stroke-1.5"
              hoverDotClass="size-2 rounded-full border border-background bg-chart-2"
            />
            <Line
              y="trackerMeanC"
              curve="linear"
              class="stroke-chart-1 stroke-2"
              hoverDotClass="size-2.5 rounded-full border-2 border-background bg-chart-1"
            />
            <PlotAxis
              placement="left"
              ticks={props.narrow ? 3 : 5}
              format={(v) => `${Math.round(v)}°`}
              labelClass="pr-2 font-mono text-(length:--type-xs) text-muted-foreground tabular-nums"
              lineClass="w-px bg-border"
            />
            <PlotAxis
              placement="bottom"
              ticks={props.narrow ? 4 : 5}
              format={(v) => formatDuration(v)}
              labelClass="pt-2 font-mono text-(length:--type-xs) text-muted-foreground tabular-nums"
              tickClass="h-1 w-px bg-border"
              lineClass="h-px bg-border"
            />
          </Plot>
        </View>
      </If>
    </Card>
  );
}

