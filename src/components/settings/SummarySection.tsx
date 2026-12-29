import { useEffect, useRef, useState } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { invoke } from "@/lib/tauri";
import { configAtom, configBaselineAtom } from "@/stores/config";
import { translationLanguageRequestAtom } from "@/stores/markdownTranslation";
import { toastsAtom } from "@/stores/toast";
import { Switch } from "@/components/ui/switch";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";

type Backend = "off" | "agent_cli" | "api_key";

interface SummarySettings {
  backend: Backend;
  agent_command: string | null;
  api_base_url: string | null;
  api_model: string | null;
  has_api_key: boolean;
  disabled_projects: string[];
  translation_language: string | null;
}

// Opt-in AI session summaries (phase 6). Two mutually-exclusive backends; the
// Rust config is a single enum, so enabling one switch here flips the other off.
export function SummarySection() {
  const setToasts = useSetAtom(toastsAtom);
  const [backend, setBackend] = useState<Backend>("off");
  const [agentCommand, setAgentCommand] = useState("");
  const [apiBaseUrl, setApiBaseUrl] = useState("");
  const [apiModel, setApiModel] = useState("");
  const [hasApiKey, setHasApiKey] = useState(false);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [language, setLanguage] = useState("");
  const languageRef = useRef<HTMLInputElement>(null);
  const guideAuto = useAtomValue(configAtom).pr_guide_auto;
  const setConfig = useSetAtom(configAtom);
  const setBaseline = useSetAtom(configBaselineAtom);
  const savingGuideAuto = useRef(false);
  const [languageRequested, setLanguageRequested] = useAtom(translationLanguageRequestAtom);

  useEffect(() => {
    if (!loaded || !languageRequested) return;
    setLanguageRequested(false);
    languageRef.current?.focus();
    languageRef.current?.scrollIntoView({ block: "center" });
  }, [loaded, languageRequested, setLanguageRequested]);

  useEffect(() => {
    invoke<SummarySettings>("summary_get_settings")
      .then((s) => {
        setBackend(s.backend);
        setAgentCommand(s.agent_command ?? "");
        setApiBaseUrl(s.api_base_url ?? "");
        setApiModel(s.api_model ?? "");
        setHasApiKey(s.has_api_key);
        setLanguage(s.translation_language ?? "");
      })
      .catch(() => {})
      .finally(() => setLoaded(true));
  }, []);

  async function persist(next: Backend) {
    try {
      await invoke("summary_set_settings", {
        backend: next,
        agentCommand: agentCommand.trim() || null,
        apiBaseUrl: apiBaseUrl.trim() || null,
        apiModel: apiModel.trim() || null,
      });
    } catch (e) {
      setToasts({ message: "Summaries", description: String(e), type: "error" });
      throw e;
    }
  }

  async function pickBackend(target: Exclude<Backend, "off">, on: boolean) {
    const next: Backend = on ? target : "off";
    const prev = backend;
    setBackend(next); // optimistic
    try {
      await persist(next);
    } catch {
      setBackend(prev); // rollback
    }
  }

  // Saved at once like the switches above, so that turning it off never waits for the Save button.
  async function pickGuideAuto(on: boolean) {
    // Two writes in flight could land out of order.
    if (savingGuideAuto.current) return;
    savingGuideAuto.current = true;
    setConfig((prev) => ({ ...prev, pr_guide_auto: on }));
    try {
      await invoke("save_config", { config: { pr_guide_auto: on } });
      setBaseline((prev) => ({ ...prev, pr_guide_auto: on }));
      // The dialog can close before the write lands, and closing puts the old value back.
      setConfig((prev) => ({ ...prev, pr_guide_auto: on }));
    } catch (e) {
      setConfig((prev) => ({ ...prev, pr_guide_auto: !on }));
      setToasts({ message: "Summaries", description: String(e), type: "error" });
    } finally {
      savingGuideAuto.current = false;
    }
  }

  async function saveFields() {
    try {
      await persist(backend);
      setToasts({ message: "Summaries", description: "Settings saved.", type: "success" });
    } catch {
      /* toast already shown */
    }
  }

  // Its own command: an invalid language must never block the backend switches.
  async function saveLanguage() {
    try {
      await invoke("summary_set_translation_language", { language: language.trim() || null });
      setToasts({ message: "Summaries", description: "Translation language saved.", type: "success" });
    } catch (e) {
      setToasts({ message: "Summaries", description: String(e), type: "error" });
    }
  }

  async function saveApiKey() {
    const key = apiKeyInput.trim();
    if (!key) return;
    try {
      await invoke("set_summary_api_key", { key });
      setHasApiKey(true);
      setApiKeyInput("");
      setToasts({ message: "Summaries", description: "API key stored in OS keyring.", type: "success" });
    } catch (e) {
      setToasts({ message: "Summaries", description: String(e), type: "error" });
    }
  }

  async function clearApiKey() {
    try {
      await invoke("clear_summary_api_key");
      setHasApiKey(false);
      setToasts({ message: "Summaries", description: "API key removed.", type: "success" });
    } catch (e) {
      setToasts({ message: "Summaries", description: String(e), type: "error" });
    }
  }

  if (!loaded) return null;

  return (
    <div className="space-y-4 pt-1">
      <div className="space-y-1">
        <h3 className="text-sm font-medium">AI summaries model</h3>
        <p className="text-xs text-muted-foreground">
          Writes a short recap of each session. The same model translates documents when you ask, and
          writes pull request guides. It gets the text it works on. Off by default. The two options
          below exclude each other.
        </p>
      </div>

      {/* Agent CLI mode */}
      <div className="flex items-start gap-3 text-sm">
        <Switch
          id="summary-agent-cli"
          checked={backend === "agent_cli"}
          onCheckedChange={(on) => pickBackend("agent_cli", on)}
          aria-label="Summarize via agent CLI"
          className="mt-1"
        />
        <label htmlFor="summary-agent-cli" className="flex flex-col gap-0.5 cursor-pointer">
          <span className="font-medium">Agent CLI (subscription, no API key)</span>
          <span className="text-xs text-muted-foreground">
            Runs your <strong>default agent</strong> headlessly on its existing subscription — no
            key. Consumes that plan's quota/rate limits. Verified for all four agents (Claude Code,
            Codex, OpenCode, Pi).
          </span>
        </label>
      </div>
      {backend === "agent_cli" && (
        <div className="ml-10 flex items-center gap-2">
          <Input
            value={agentCommand}
            onChange={(e) => setAgentCommand(e.target.value)}
            placeholder="Default agent (leave empty)"
            aria-label="Override summary binary"
            className="max-w-[260px]"
          />
          <Button variant="outline" size="sm" onClick={saveFields}>
            Save
          </Button>
        </div>
      )}
      {backend === "agent_cli" && (
        <p className="ml-10 -mt-2 text-[11px] text-muted-foreground">
          Optional: a binary to override the default agent (invoked as{" "}
          <code className="text-[10px]">&lt;binary&gt; -p</code>). Leave empty to use your Settings
          default agent.
        </p>
      )}

      {/* API key mode */}
      <div className="flex items-start gap-3 text-sm">
        <Switch
          id="summary-api-key"
          checked={backend === "api_key"}
          onCheckedChange={(on) => pickBackend("api_key", on)}
          aria-label="Summarize via API key"
          className="mt-1"
        />
        <label htmlFor="summary-api-key" className="flex flex-col gap-0.5 cursor-pointer">
          <span className="font-medium">API key (any provider)</span>
          <span className="text-xs text-muted-foreground">
            Calls a provider-agnostic OpenAI-compatible endpoint. The key is stored in your OS
            keyring, never on disk.
          </span>
        </label>
      </div>
      {backend === "api_key" && (
        <div className="ml-10 space-y-2">
          <Input
            value={apiBaseUrl}
            onChange={(e) => setApiBaseUrl(e.target.value)}
            placeholder="https://api.openai.com/v1"
            aria-label="API base URL"
          />
          <Input
            value={apiModel}
            onChange={(e) => setApiModel(e.target.value)}
            placeholder="gpt-4o-mini"
            aria-label="Model"
            className="max-w-[260px]"
          />
          <div className="flex items-center gap-2">
            <Input
              type="password"
              value={apiKeyInput}
              onChange={(e) => setApiKeyInput(e.target.value)}
              placeholder={hasApiKey ? "•••••••• (stored)" : "API key"}
              aria-label="API key"
              className="max-w-[260px]"
            />
            <Button variant="outline" size="sm" onClick={saveApiKey} disabled={!apiKeyInput.trim()}>
              Save key
            </Button>
            {hasApiKey && (
              <Button variant="ghost" size="sm" onClick={clearApiKey}>
                Clear
              </Button>
            )}
          </div>
          <Button variant="outline" size="sm" onClick={saveFields}>
            Save endpoint
          </Button>
        </div>
      )}

      <div className="flex items-start gap-3 text-sm">
        <Switch
          id="summary-pr-guide-auto"
          checked={guideAuto}
          onCheckedChange={(on) => void pickGuideAuto(on)}
          disabled={backend === "off"}
          aria-label="Write the guide when I open it"
          className="mt-1"
        />
        <label htmlFor="summary-pr-guide-auto" className="flex flex-col gap-0.5 cursor-pointer">
          <span className="font-medium">Write the guide when I open it</span>
          <span className="text-xs text-muted-foreground">
            Switching a pull request to its Guide view sends the title, the description and the diff
            to this model. When off, only the Write guide button does. Needs one of the options
            above.
          </span>
        </label>
      </div>

      <div className="space-y-1">
        <label htmlFor="translation-language" className="text-sm font-medium">
          Translation language
        </label>
        <p className="text-xs text-muted-foreground">
          The language that markdown views are translated into. Write any language, for example
          French or Brazilian Portuguese.
        </p>
        <div className="flex items-center gap-2">
          <Input
            ref={languageRef}
            id="translation-language"
            value={language}
            onChange={(e) => setLanguage(e.target.value)}
            placeholder="Spanish"
            className="max-w-[260px]"
          />
          <Button variant="outline" size="sm" onClick={saveLanguage}>
            Save
          </Button>
        </div>
      </div>
    </div>
  );
}
