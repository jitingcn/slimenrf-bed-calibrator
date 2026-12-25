import { List, Text, View } from "nsh";

import {
  clearVisibleLogs,
  copyVisibleLogs,
  filteredLogs,
  logFilter,
  type LogFilter,
} from "../store/appStore";
import { tr } from "../store/i18n";
import type { LogLevel } from "../transport";
import { Button, Icon, Tabs } from "../ui";

function levelClass(level: LogLevel): string {
  if (level === "error") return "text-danger-text font-semibold";
  if (level === "warn") return "text-warning font-medium";
  if (level === "event") return "text-console-foreground font-medium";
  return "text-console-muted";
}

export function LogConsole() {
  const filterOptions = () => [
    { value: "all" as LogFilter, label: tr("log.filter.all"), testID: "log-filter-all" },
    { value: "events" as LogFilter, label: tr("log.filter.events"), testID: "log-filter-events" },
    {
      value: "warnings" as LogFilter,
      label: tr("log.filter.warnings"),
      testID: "log-filter-warnings",
    },
  ];

  return (
    <View class="h-32 shrink-0 overflow-hidden rounded-(--radius-lg) border border-border bg-console md:h-36 lg:h-44">
      <View class="flex-row flex-wrap items-center justify-between gap-2 border-b border-border/30 px-3 py-1.5">
        <View class="flex-row items-center gap-2">
          <Icon name="terminal" size={14} tone="console-muted" />
          <Text class="text-(length:--type-xs) font-semibold text-console-foreground">
            {tr("log.title")}
          </Text>
          <Tabs
            size="sm"
            variant="console"
            options={filterOptions()}
            value={logFilter()}
            onChange={(e) => logFilter.set(e.value)}
          />
        </View>

        <View class="flex-row items-center gap-1">
          <Button
            testID="log-copy-btn"
            size="sm"
            variant="console"
            icon="copy"
            label={tr("log.copy")}
            disabled={filteredLogs().length === 0}
            onPress={() => void copyVisibleLogs()}
          />
          <Button
            testID="log-clear-btn"
            size="sm"
            variant="console"
            icon="eraser"
            label={tr("log.clear")}
            disabled={filteredLogs().length === 0}
            onPress={clearVisibleLogs}
          />
        </View>
      </View>

      <If
        when={filteredLogs().length > 0}
        else={
          <View class="flex-1 items-center justify-center p-3">
            <Text class="font-mono text-(length:--type-xs) text-console-muted">
              {tr("log.empty")}
            </Text>
          </View>
        }
      >
        <List
          each={filteredLogs()}
          keyExtractor={(row) => String(row.seq)}
          estimatedItemSize={22}
          class="flex-1"
          contentClass="px-3 py-1.5"
        >
          {(entry) => (
            <View class="flex-row items-start gap-2 py-0.5">
              <Text class="shrink-0 font-mono text-(length:--type-xs) text-console-muted tabular-nums">
                {entry().time}
              </Text>
              <Text class={`min-w-0 flex-1 font-mono text-(length:--type-xs) ${levelClass(entry().level)}`}>
                {entry().text}
              </Text>
            </View>
          )}
        </List>
      </If>
    </View>
  );
}

