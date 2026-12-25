import { cleanup, computed, effect, mount, View, windowSize } from "nsh";
import {
  Application,
  currentWindow,
  isAvailable as isDesktopAvailable,
  Menu,
  Window,
} from "nsh/desktop";

import { PrinterDialog } from "./src/components/PrinterDialog";
import { TitleBar } from "./src/components/TitleBar";
import { WorkbenchPage } from "./src/pages/WorkbenchPage";
import {
  cycleThemePreference,
  dismissToast,
  initAppStore,
  isBusy,
  showGallery,
  shutdownBackend,
  stopActiveTask,
  themePreference,
  toasts,
} from "./src/store/appStore";
import { toggleLocale, tr } from "./src/store/i18n";
import { AlertDialog, Toast, ToastStack } from "./src/ui";
import { UiGallery } from "./src/ui/Gallery";

function AppShell() {
  const stopStore = initAppStore();
  cleanup(stopStore);

  const narrow = computed(() => windowSize().width < 880);

  if (isDesktopAvailable) {
    const win = currentWindow();
    let closingPromptOpen = false;

    effect(() => {
      win.set({
        title: tr("app.title"),
        closeOnPress: !isBusy(),
      });
    });

    const handleCloseAttempt = async (quitAfter: boolean) => {
      if (!isBusy()) {
        if (quitAfter) {
          Application.quit();
        } else {
          win.close();
        }
        return;
      }
      if (closingPromptOpen) return;
      closingPromptOpen = true;
      try {
        const res = await AlertDialog.show({
          title: tr("close.title"),
          description: tr("close.message"),
          actions: [
            { id: "keep", label: tr("close.keepRunning"), role: "cancel" },
            { id: "stop", label: tr("close.stopAndQuit"), role: "destructive" },
          ],
        });
        if (res.action === "stop") {
          await stopActiveTask();
          await shutdownBackend();
          if (quitAfter) {
            Application.quit();
          } else {
            win.close();
          }
        }
      } finally {
        closingPromptOpen = false;
      }
    };

    const offClosePress = win.on("closePress", () => {
      if (isBusy()) {
        void handleCloseAttempt(false);
      }
    });
    const offQuitReq = Application.on("quitRequest", () => {
      void handleCloseAttempt(true);
    });
    const offQuit = Application.on("quit", async () => {
      await shutdownBackend();
    });
    const offReopen = Application.on("reopen", () => {
      win.show();
      win.focus();
    });

    cleanup(() => {
      offClosePress();
      offQuitReq();
      offQuit();
      offReopen();
    });

    effect(() => {
      const themeKey =
        themePreference() === "light"
          ? "app.theme.light"
          : themePreference() === "dark"
            ? "app.theme.dark"
            : "app.theme.system";
      Menu.setApplicationMenu([
        {
          label: tr("app.title"),
          submenu: [
            {
              label: tr("app.lang.label"),
              shortcut: "mod+shift+l",
              onSelect: () => toggleLocale(),
            },
            {
              label: tr(themeKey),
              shortcut: "mod+shift+t",
              onSelect: () => cycleThemePreference(),
            },
            { type: "separator" },
            {
              label: tr("app.gallery"),
              shortcut: "mod+shift+g",
              checked: showGallery(),
              onSelect: () => showGallery.update((v) => !v),
            },
            { type: "separator" },
            { role: "quit" },
          ],
        },
      ]);
    });
  }

  return (
    <View class="flex-1 bg-background text-foreground">
      <TitleBar narrow={narrow()} />
      <If when={showGallery()} else={<WorkbenchPage narrow={narrow()} />}>
        <UiGallery onBack={() => showGallery.set(false)} />
      </If>
      <PrinterDialog />
      <ToastStack>
        <Each of={toasts()} key={(item) => item.id}>
          {(item) => (
            <Toast
              title={item().title}
              description={item().description}
              tone={item().tone}
              onDismissRequest={() => dismissToast(item().id)}
            />
          )}
        </Each>
      </ToastStack>
    </View>
  );
}

export default AppShell;

mount(() => (
  <Window
    id="main"
    title={tr("app.title")}
    defaultSize={{ width: 1220, height: 820 }}
    minSize={{ width: 880, height: 620 }}
    restoreBounds
    titleBar={{ style: "hidden", height: 44 }}
  >
    <AppShell />
  </Window>
));
