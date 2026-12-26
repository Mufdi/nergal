import { useEffect, useRef } from "react";
import { Check } from "lucide-react";
import { useAtomValue, useSetAtom } from "jotai";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import { visiblePanelButtonTypes } from "@/components/layout/topBarPanels";
import * as terminalService from "@/components/terminal/terminalService";
import { invoke } from "@/lib/tauri";
import {
  FEATURE_GROUPS,
  FEATURE_ITEMS,
  comboText,
  shortcutCombos,
  teachingLine,
  type FeatureItem,
} from "@/lib/onboarding/items";
import { configAtom, settingsSectionRequestAtom } from "@/stores/config";
import { onboardingProgressAtom, setFeatureDone } from "@/stores/onboarding";
import {
  commandPaletteOpenAtom,
  focusZoneAtom,
  openPanel,
  openShellPane,
  paletteArmedAtom,
  resolvedShortcutsAtom,
  setTerminalFullscreen,
  shortcutRegistryAtom,
  showQuake,
} from "@/stores/shortcuts";
import { startLeaderPending } from "@/stores/leader";
import { scratchpadFocusSignalAtom, scratchpadOpenAtom } from "@/stores/scratchpad";
import { activeSessionIdAtom, activeWorkspaceAtom } from "@/stores/workspace";
import { focusPaneByKeyAction } from "@/stores/panes";
import { terminalFullscreenAtom } from "@/stores/layout";
import { closeZenModeAtom, prZenAtom, zenModeAtom } from "@/stores/zenMode";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import { isZenCovering } from "@/lib/zenCover";
import { activePlanCapabilityAtom } from "@/stores/plan";
import { obsidianEnabledAtom } from "@/stores/obsidian";
import { clickupConfiguredAtom } from "@/stores/clickup";
import { linearConfiguredAtom } from "@/stores/linear";
import { toastsAtom } from "@/stores/toast";
import { appStore } from "@/stores/jotaiStore";

interface Props {
  /// Closes Settings and runs `run` once the dialog is gone, leaving the keyboard to it.
  closeThen: (run: () => void) => void;
}

interface GuideSkillPaths {
  claude: string | null;
  codex: string | null;
}

// Base UI dialogs never match :focus-visible in WebKitGTK, so the ring is on :focus.
const FOCUS_RING = "nergal-focus-ring";

function leaveZen(): void {
  if (!isZenCovering(appStore.get(zenModeAtom), appStore.get(conflictsZenOpenAtom), appStore.get(prZenAtom))) return;
  appStore.set(closeZenModeAtom);
  appStore.set(conflictsZenOpenAtom, false);
}

function uncoverWorkspace(): void {
  if (appStore.get(terminalFullscreenAtom)) setTerminalFullscreen(false);
  leaveZen();
}

function focusTerminal(): void {
  appStore.set(focusZoneAtom, "terminal");
  terminalService.focusActive("center", { force: true });
}

export function GettingStartedSection({ closeThen }: Props) {
  const registry = useAtomValue(resolvedShortcutsAtom);
  const defaults = useAtomValue(shortcutRegistryAtom);
  const config = useAtomValue(configAtom);
  const done = useAtomValue(onboardingProgressAtom).done;
  const sessionId = useAtomValue(activeSessionIdAtom);
  const workspace = useAtomValue(activeWorkspaceAtom);
  const planAvailable = useAtomValue(activePlanCapabilityAtom)?.kind !== "NotApplicable";
  const obsidianEnabled = useAtomValue(obsidianEnabledAtom);
  const clickupConfigured = useAtomValue(clickupConfiguredAtom);
  const linearConfigured = useAtomValue(linearConfiguredAtom);
  const requestSection = useSetAtom(settingsSectionRequestAtom);
  const pushToast = useSetAtom(toastsAtom);
  // State would let the second click of a double click through before the next render.
  const asking = useRef(false);

  const agentControlOn = config.agent_control?.enabled === true;
  const switchedOn: Record<string, boolean> = {
    "agent-control": agentControlOn,
    "free-mode": agentControlOn && config.agent_control?.free_mode === true,
  };
  useEffect(() => {
    for (const [id, on] of Object.entries(switchedOn)) if (on) setFeatureDone(id, true);
  }, [switchedOn["agent-control"], switchedOn["free-mode"]]);

  const visiblePanels = visiblePanelButtonTypes({
    planAvailable,
    obsidianEnabled,
    clickupConfigured,
    linearConfigured,
    crossSessionEnabled: config.cross_session?.enabled === true,
    agentControlEnabled: agentControlOn,
  });

  function combosOf(item: FeatureItem): string[] | null | undefined {
    if (!item.shortcutId) return undefined;
    const binding = (id: string) => ({
      keys: registry.find((a) => a.id === id)?.keys ?? "",
      fallback: defaults.find((a) => a.id === id)?.keys ?? "",
    });
    return shortcutCombos(binding(item.shortcutId), binding("leader"));
  }

  const isDone = (item: FeatureItem) => done.includes(item.id) || switchedOn[item.id] === true;

  function setupSectionFor(item: FeatureItem) {
    const target = item.try;
    if (target.kind === "settings") return target.section;
    if (target.kind === "panel" && target.setup && !visiblePanels.includes(target.panel)) return target.setup;
    return null;
  }

  function blockedReason(item: FeatureItem): string | null {
    const target = item.try;
    if (setupSectionFor(item) !== null) return null;
    if (target.kind !== "panel" && target.kind !== "shell-pane" && target.kind !== "quake") return null;
    if (sessionId === null) return "Open a session first";
    if (target.kind === "panel" && target.panel === "plan" && !planAvailable) {
      return "This session's agent has no plans";
    }
    return null;
  }

  function tryItem(item: FeatureItem) {
    const section = setupSectionFor(item);
    if (section !== null) {
      requestSection(section);
      // The pressed button is gone with its section, and the focus with it.
      requestAnimationFrame(() =>
        document.querySelector<HTMLElement>('[data-section-id][data-active="true"]')?.focus(),
      );
      return;
    }
    const target = item.try;
    switch (target.kind) {
      case "palette":
        closeThen(() => {
          appStore.set(paletteArmedAtom, true);
          appStore.set(commandPaletteOpenAtom, true);
        });
        break;
      case "leader":
        // The leader takes no focus: without this, a key pressed after it lapses goes nowhere.
        closeThen(() => {
          focusTerminal();
          startLeaderPending();
        });
        break;
      case "scratchpad":
        closeThen(() => {
          appStore.set(scratchpadOpenAtom, true);
          // An already open scratchpad takes the keyboard only when the signal moves.
          requestAnimationFrame(() => appStore.set(scratchpadFocusSignalAtom, (n) => n + 1));
        });
        break;
      case "quake":
      case "shell-pane":
      case "panel":
        closeThen(() => {
          uncoverWorkspace();
          if (target.kind === "panel") openPanel(target.panel);
          else if (target.kind === "quake") showQuake();
          else openShellPane();
        });
        break;
    }
  }

  async function askAgent() {
    const session = workspace?.sessions.find((s) => s.id === sessionId);
    if (!sessionId || asking.current) return;
    asking.current = true;
    const fail = (description: string) => {
      asking.current = false;
      pushToast({ message: "Could not ask your agent", description, type: "error" });
    };
    let text: string;
    try {
      const paths = await invoke<GuideSkillPaths>("install_guide_skill");
      const path = session?.agent_id === "codex" ? paths.codex : paths.claude;
      if (!path) {
        fail("The guide skill was not installed. A nergal-guide skill that Nergal does not manage may already exist.");
        return;
      }
      const shortcuts = FEATURE_ITEMS.flatMap((item) => {
        const combos = combosOf(item);
        return combos === undefined ? [] : [`${item.title}=${combos ? comboText(combos) : "unbound"}`];
      });
      text = teachingLine(path, shortcuts, FEATURE_ITEMS.filter(isDone).map((i) => i.title));
    } catch (err) {
      fail(String(err));
      return;
    }
    try {
      await invoke("terminal_paste", { sessionId, text });
    } catch (err) {
      fail(`The guide skill is installed, but the request was not written. Check that the active session is running. (${String(err)})`);
      return;
    }
    closeThen(() => {
      leaveZen();
      appStore.set(focusPaneByKeyAction, sessionId);
      focusTerminal();
    });
  }

  return (
    <div className="space-y-5">
      <div className="space-y-2">
        <p className="text-sm font-medium">{`${FEATURE_ITEMS.filter(isDone).length} of ${FEATURE_ITEMS.length} done`}</p>
        <p className="text-xs text-muted-foreground">
          A feature is marked done when you use it. You can also mark it by hand.
        </p>
        <Button size="sm" className={FOCUS_RING} disabled={sessionId === null} onClick={() => void askAgent()}>
          Ask my agent to teach me
        </Button>
        <p className="text-xs text-muted-foreground">
          {sessionId === null
            ? "Open a session first."
            : "Installs the nergal-guide skill and writes a request in the prompt of the active session. You send it."}
        </p>
      </div>

      {FEATURE_GROUPS.map((group) => (
        <section key={group} className="space-y-1">
          <h3 className="text-[10px] font-semibold uppercase tracking-wider text-muted-foreground">{group}</h3>
          {FEATURE_ITEMS.filter((i) => i.group === group).map((item) => {
            const combos = combosOf(item);
            const blocked = blockedReason(item);
            const titleId = `getting-started-${item.id}`;
            return (
              <div key={item.id} className="flex items-start gap-3 border-b border-border/40 py-2">
                <div className="min-w-0 flex-1 space-y-0.5">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span id={titleId} className="text-sm font-medium">{item.title}</span>
                    {combos?.map((combo, i) => <Kbd key={i} keys={combo} />)}
                    {combos === null && <span className="text-[10px] text-muted-foreground">unbound</span>}
                  </div>
                  <p className="text-xs">{item.purpose}</p>
                  {item.use && <p className="text-xs text-muted-foreground">{item.use}</p>}
                  {blocked && <p className="text-xs text-muted-foreground">{blocked}</p>}
                </div>
                <Button
                  variant="outline"
                  size="sm"
                  className={FOCUS_RING}
                  aria-describedby={titleId}
                  disabled={blocked !== null}
                  onClick={() => tryItem(item)}
                >
                  Try it
                </Button>
                <label className="flex items-center gap-1.5 pt-1.5 text-xs text-muted-foreground">
                  {/* WebKitGTK draws a native checkbox as a white square and ignores its focus ring. */}
                  <span className="relative flex">
                    <input
                      type="checkbox"
                      className={`peer size-3.5 appearance-none rounded border border-muted-foreground checked:border-primary checked:bg-primary disabled:opacity-60 ${FOCUS_RING}`}
                      aria-label={`Done: ${item.title}`}
                      checked={isDone(item)}
                      disabled={switchedOn[item.id] === true}
                      onChange={(e) => setFeatureDone(item.id, e.target.checked)}
                    />
                    <Check
                      size={10}
                      strokeWidth={3}
                      className="pointer-events-none absolute inset-0 m-auto hidden text-primary-foreground peer-checked:block"
                    />
                  </span>
                  Done
                </label>
              </div>
            );
          })}
        </section>
      ))}
    </div>
  );
}
