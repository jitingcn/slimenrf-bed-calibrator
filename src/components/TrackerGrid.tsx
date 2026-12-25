import { computed, Scroll, Text, View } from "nsh";

import {
  isBusy,
  isTrackerSelectedInDraft,
  selectAllTrackers,
  snapshot,
  startEngineAction,
  toggleTrackerInProfile,
} from "../store/appStore";
import { tr } from "../store/i18n";
import {
  Badge,
  Button,
  Card,
  CardDescription,
  CardHeader,
  CardTitle,
  EmptyState,
  Icon,
  SelectableCard,
  type BadgeTone,
} from "../ui";

export function TrackerGrid() {
  const trackers = computed(() => snapshot().trackers);
  const stageTarget = () => snapshot().stageTargetC;
  const hasNegativeTemp = computed(() => trackers().some((t) => t.tempC < 0));

  return (
    <Card class="flex-1 min-h-0">
      <CardHeader class="flex-row flex-wrap items-center justify-between gap-2">
        <View class="min-w-0 flex-1 gap-0.5">
          <CardTitle>{tr("trackers.title")}</CardTitle>
          <CardDescription>{tr("trackers.subtitle")}</CardDescription>
        </View>
        <View class="flex-row items-center gap-2">
          <Button
            size="sm"
            variant="outline"
            icon="check"
            label={tr("trackers.selectAll")}
            disabled={isBusy() || trackers().length === 0}
            onPress={selectAllTrackers}
          />
          <Button
            size="sm"
            variant="secondary"
            icon="refresh-cw"
            label={tr("rail.checkTrackers")}
            disabled={isBusy()}
            onPress={() => void startEngineAction("readTemp", { readSeconds: 8 })}
          />
        </View>
      </CardHeader>

      <If when={hasNegativeTemp()}>
        <View class="flex-row items-center gap-2 rounded-(--radius) border border-destructive/40 bg-danger-soft px-3 py-2">
          <Icon name="alert-triangle" size={16} tone="danger-text" />
          <Text class="min-w-0 flex-1 text-(length:--type-xs) font-medium text-danger-text">
            {tr("trackers.magWarn")}
          </Text>
        </View>
      </If>

      <If
        when={trackers().length > 0}
        else={
          <EmptyState
            title={tr("trackers.emptyTitle")}
            description={tr("trackers.emptyDesc")}
            class="flex-1"
            action={
              <Button
                size="sm"
                variant="secondary"
                icon="thermometer"
                label={tr("rail.checkTrackers")}
                disabled={isBusy()}
                onPress={() => void startEngineAction("readTemp", { readSeconds: 8 })}
              />
            }
          />
        }
      >
        <Scroll class="flex-1" contentClass="flex-row flex-wrap gap-2.5 pb-2">
          <Each of={trackers()} key={(t) => t.trackerId}>
            {(item) => {
              const selected = () =>
                isBusy() ? item().selected : isTrackerSelectedInDraft(item().trackerId);

              const badgeInfo = (): { label: string; tone: BadgeTone } => {
                const t = item();
                if (!selected()) return { label: tr("trackers.excluded"), tone: "neutral" };
                if (t.stale) return { label: tr("trackers.stale"), tone: "danger" };
                if (t.inBand) return { label: tr("trackers.inBand"), tone: "success" };
                return { label: tr("trackers.heating"), tone: "info" };
              };

              const deltaText = () => {
                const goal = stageTarget();
                if (goal === null) return "";
                const diff = item().tempC - goal;
                return `${diff >= 0 ? "+" : ""}${diff.toFixed(1)} °C`;
              };

              return (
                <SelectableCard
                  testID={`tracker-card-${item().trackerId}`}
                  selected={selected()}
                  danger={item().stale}
                  disabled={isBusy()}
                  accessibilityLabel={tr("trackers.cardA11y", {
                    id: item().trackerId,
                    temp: item().tempC.toFixed(1),
                    state: badgeInfo().label,
                  })}
                  onPress={() => toggleTrackerInProfile(item().trackerId)}
                  class="w-48"
                >
                  <View class="flex-row items-center justify-between gap-2">
                    <Text class="font-mono text-(length:--type-sm) font-semibold text-foreground">
                      #{item().trackerId}
                    </Text>
                    <Badge label={badgeInfo().label} tone={badgeInfo().tone} />
                  </View>

                  <View class="flex-row items-baseline justify-between gap-2">
                    <Text
                      class={`font-mono text-(length:--type-xl) font-semibold tabular-nums ${
                        item().tempC >= 45.0 || item().tempC < 0
                          ? "text-danger-text"
                          : "text-foreground"
                      }`}
                    >
                      {item().tempC.toFixed(1)}°C
                    </Text>
                    <If when={deltaText().length > 0}>
                      <Text class="font-mono text-(length:--type-xs) text-muted-foreground tabular-nums">
                        {deltaText()}
                      </Text>
                    </If>
                  </View>

                  <View class="flex-row items-center justify-between gap-2">
                    <Text class="font-mono text-(length:--type-xs) text-muted-foreground tabular-nums">
                      {tr("trackers.rssi")} {item().rssi}
                    </Text>
                    <Text class="font-mono text-(length:--type-xs) text-muted-foreground tabular-nums">
                      {item().ageSeconds.toFixed(1)}s
                    </Text>
                  </View>
                </SelectableCard>
              );
            }}
          </Each>
        </Scroll>
      </If>
    </Card>
  );
}

