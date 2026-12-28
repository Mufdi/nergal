import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useAtomValue } from "jotai";
import { open as openShell } from "@tauri-apps/plugin-shell";
import { ArrowLeft, ExternalLink } from "lucide-react";
import { ClaudeIcon } from "@/components/icons/ClaudeIcon";
import { PanelHintFooter } from "@/components/ui/PanelHintFooter";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { focusIfPanelZone } from "@/lib/panelFocus";
import type { SidebarRowHint } from "@/lib/sidebarHints";
import { invoke, subscribe } from "@/lib/tauri";
import { activityTimeLabel } from "@/stores/agentActivity";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { activeSessionAtom } from "@/stores/workspace";
import { previewDocument } from "./previewDocument";
import { tooHeavyToPreview } from "./previewWeight";

interface ArtifactEntry {
  id: string;
  title: string;
  version: string;
  published_at: string;
  url: string | null;
  has_page: boolean;
  earlier: boolean;
}

interface ArtifactList {
  conversation: string | null;
  entries: ArtifactEntry[];
}

interface Preview {
  entry: ArtifactEntry;
  conversation: string | null;
  document: string | null;
  error: string | null;
}

const GALLERY_URL = "https://claude.ai/code/artifacts";

const EMPTY_TEXT = "No artifacts published in this conversation.";

const RELOAD_EVENTS = ["stop", "subagent_stop", "session_start"];

const LIST_HINTS: SidebarRowHint[] = [
  { keys: ["arrowup", "arrowdown"], label: "move" },
  { keys: ["enter"], label: "preview" },
  { keys: ["o"], label: "open link" },
];

const PREVIEW_HINTS: SidebarRowHint[] = [
  { keys: ["escape"], label: "back" },
  { keys: ["o"], label: "open link" },
];

const ICON_BUTTON =
  "flex size-6 shrink-0 cursor-pointer items-center justify-center rounded text-muted-foreground transition-colors hover:bg-secondary/60 hover:text-foreground";

function openLink(url: string) {
  openShell(url).catch((err) => console.error("[artifacts] open link failed:", err));
}

function publishedLabel(publishedAt: string): string {
  const ts = Date.parse(publishedAt);
  return Number.isNaN(ts) ? "" : activityTimeLabel(ts, Date.now());
}

function Message({ text }: { text: string }) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center text-muted-foreground">
      <ClaudeIcon size={20} className="opacity-50" />
      <p className="text-[11px]">{text}</p>
    </div>
  );
}

function Loading() {
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-muted-foreground">
      <ProgressBar className="max-w-32" />
      <p className="text-[11px]">Loading…</p>
    </div>
  );
}

function keepFocusInside(root: HTMLElement | null) {
  if (root?.contains(document.activeElement)) root.focus({ preventScroll: true });
}

function GalleryHeader({ onOpened }: { onOpened: () => void }) {
  return (
    <div className="flex h-8 shrink-0 items-center justify-end border-b border-border px-2">
      <button
        type="button"
        onClick={() => {
          openLink(GALLERY_URL);
          // A button that keeps the focus would open the gallery again on Enter.
          onOpened();
        }}
        className="flex h-6 cursor-pointer items-center gap-1.5 rounded px-1.5 text-[11px] text-muted-foreground transition-colors hover:bg-secondary/60 hover:text-foreground"
      >
        All account artifacts
        <ExternalLink size={12} />
      </button>
    </div>
  );
}

function GroupHeading({ text }: { text: string }) {
  return (
    <li className="px-4 pt-1.5 pb-0.5 text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
      {text}
    </li>
  );
}

export function ArtifactsPanel() {
  const session = useAtomValue(activeSessionAtom);
  const emptyRef = useRef<HTMLDivElement>(null);
  if (!session) {
    return (
      <div ref={emptyRef} tabIndex={-1} className="flex h-full flex-col bg-card text-foreground outline-none">
        <GalleryHeader onOpened={() => keepFocusInside(emptyRef.current)} />
        <Message text={EMPTY_TEXT} />
      </div>
    );
  }
  return <SessionArtifacts key={session.id} sessionId={session.id} isClaude={session.agent_id === "claude-code"} />;
}

function SessionArtifacts({ sessionId, isClaude }: { sessionId: string; isClaude: boolean }) {
  const [list, setList] = useState<ArtifactList | null>(null);
  const [listFailed, setListFailed] = useState(false);
  const [preview, setPreview] = useState<Preview | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const listRequest = useRef(0);
  const previewRequest = useRef(0);
  const previewRef = useRef(preview);
  previewRef.current = preview;
  const entries = list?.entries ?? [];
  const entriesRef = useRef(entries);
  entriesRef.current = entries;
  const conversationRef = useRef<string | null>(null);
  conversationRef.current = list?.conversation ?? null;
  const rememberedId = useRef<string | null>(null);

  const keepKeyboard = useCallback(() => keepFocusInside(rootRef.current), []);

  const closePreview = useCallback(() => {
    previewRequest.current += 1;
    keepKeyboard();
    setPreview(null);
  }, [keepKeyboard]);

  const load = useCallback(() => {
    const request = ++listRequest.current;
    invoke<ArtifactList>("list_published_artifacts", { sessionId })
      .then((reply) => {
        if (request !== listRequest.current) return;
        const open = previewRef.current;
        if (open && open.conversation !== reply.conversation) closePreview();
        setList(reply);
        setListFailed(false);
      })
      .catch((err) => {
        if (request !== listRequest.current) return;
        console.error("[artifacts] list failed:", err);
        setListFailed(true);
      });
  }, [sessionId, closePreview]);

  useEffect(() => {
    if (!isClaude) return;
    load();
    return subscribe<{ event_type: string; nergal_session_id?: string }>("hook:event", (event) => {
      if (event.nergal_session_id === sessionId && RELOAD_EVENTS.includes(event.event_type)) load();
    });
  }, [isClaude, sessionId, load]);

  useEffect(() => {
    const timer = setTimeout(() => {
      const root = rootRef.current;
      if (root && !root.contains(document.activeElement)) focusIfPanelZone(root);
    }, 50);
    return () => clearTimeout(timer);
  }, []);

  // React never writes the cursor attribute: global list navigation moves it in the DOM, so a
  // value from state would undo the user's move on the next render.
  useLayoutEffect(() => {
    const root = rootRef.current;
    if (!root || root.querySelector("[data-nav-selected='true']")) return;
    const items = Array.from(root.querySelectorAll<HTMLElement>("[data-nav-item]"));
    const item = items.find((el) => el.dataset.artifactId === rememberedId.current) ?? items[0];
    item?.setAttribute("data-nav-selected", "true");
  });

  function rows(): HTMLElement[] {
    return Array.from(rootRef.current?.querySelectorAll<HTMLElement>("[data-nav-item]") ?? []);
  }

  function select(row: HTMLElement) {
    for (const other of rows()) other.removeAttribute("data-nav-selected");
    row.setAttribute("data-nav-selected", "true");
    row.scrollIntoView({ block: "nearest" });
    // The heading above the first row takes no selection, so it would stay out of view.
    const list = row.closest("ul");
    if (list && row === rows()[0]) list.scrollTop = 0;
    rememberedId.current = row.dataset.artifactId ?? null;
  }

  function selectedEntry(): ArtifactEntry | undefined {
    const row = rows().find((el) => el.dataset.navSelected === "true");
    return entriesRef.current.find((e) => e.id === row?.dataset.artifactId);
  }

  function openPreview(entry: ArtifactEntry) {
    if (!entry.has_page) return;
    const request = ++previewRequest.current;
    rememberedId.current = entry.id;
    keepKeyboard();
    setPreview({ entry, conversation: conversationRef.current, document: null, error: null });
    const settle = (result: Pick<Preview, "document" | "error">) => {
      if (request !== previewRequest.current) return;
      setPreview((current) => current && { ...current, ...result });
    };
    invoke<string>("read_published_artifact", { sessionId, artifactId: entry.id })
      .then((page) =>
        settle(
          tooHeavyToPreview(page)
            ? { document: null, error: "This page is too heavy to preview." }
            : { document: previewDocument(page), error: null },
        ),
      )
      .catch((err) => {
        console.error("[artifacts] read failed:", err);
        settle({ document: null, error: "Could not read this page." });
      });
  }

  const onKeyRef = useRef<(e: KeyboardEvent) => void>(() => {});
  onKeyRef.current = (e) => {
    if (e.defaultPrevented || appStore.get(leaderPendingAtom)) return;
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const target = e.target as HTMLElement | null;
    if (!target?.closest("[data-focus-zone='panel']")) return;
    if (target.closest("input, textarea, [contenteditable='true'], [role='dialog'], [role='listbox']")) return;
    const open = previewRef.current;

    if (e.code === "KeyO") {
      const url = (open ? open.entry : selectedEntry())?.url;
      if (!url) return;
      e.preventDefault();
      openLink(url);
      return;
    }
    if (open) {
      if (e.key !== "Escape") return;
      e.preventDefault();
      closePreview();
      return;
    }
    if (e.key === "Enter") {
      const entry = selectedEntry();
      if (!entry || target.closest("button, [role='button']")) return;
      e.preventDefault();
      openPreview(entry);
      return;
    }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const items = rows();
    if (items.length === 0) return;
    e.preventDefault();
    const index = items.findIndex((el) => el.dataset.navSelected === "true");
    const step = e.key === "ArrowDown" ? 1 : -1;
    select(items[Math.min(Math.max(index + step, 0), items.length - 1)]);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => onKeyRef.current(e);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  function renderBody() {
    if (!isClaude) return <Message text="Artifacts come from Claude Code sessions." />;
    if (preview) return renderPreview(preview);
    if (listFailed) return <Message text="Could not read the artifacts." />;
    if (!list) return <Loading />;
    if (entries.length === 0) return <Message text={EMPTY_TEXT} />;
    const current = entries.filter((entry) => !entry.earlier);
    const earlier = entries.filter((entry) => entry.earlier);
    // One array of siblings keeps a row's DOM node, and its selection, when it changes group.
    const items =
      earlier.length === 0
        ? current.map(renderRow)
        : [
            <GroupHeading key="heading:current" text="This conversation" />,
            ...(current.length > 0
              ? current.map(renderRow)
              : [
                  <li key="empty:current" className="px-4 py-1.5 text-[11px] text-muted-foreground">
                    {EMPTY_TEXT}
                  </li>,
                ]),
            <GroupHeading key="heading:earlier" text="Earlier in this session" />,
            ...earlier.map(renderRow),
          ];
    return <ul className="min-h-0 flex-1 overflow-y-auto py-1">{items}</ul>;
  }

  function renderRow(entry: ArtifactEntry) {
    return (
      <li key={`row:${entry.id}`} className="mx-1.5 my-0.5 flex items-center gap-1">
        <Tooltip>
          <TooltipTrigger
            render={
              <div
                data-nav-item
                data-artifact-id={entry.id}
                onClick={(e) => {
                  select(e.currentTarget);
                  openPreview(entry);
                }}
                className={`min-w-0 flex-1 rounded-lg px-2.5 py-1.5 ${entry.has_page ? "cursor-pointer" : ""}`}
              />
            }
          >
            <div className="truncate text-xs font-medium">{entry.title}</div>
            <div className="mt-0.5 flex items-center gap-2 text-[10px] text-muted-foreground">
              <span className="shrink-0 tabular-nums">{entry.version}</span>
              <span className="shrink-0 tabular-nums">{publishedLabel(entry.published_at)}</span>
              {!entry.has_page && <span className="truncate">No preview</span>}
            </div>
          </TooltipTrigger>
          <TooltipContent side="left" className="max-w-xs break-all">
            {entry.title}
          </TooltipContent>
        </Tooltip>
        {entry.url && <OpenButton title={entry.title} url={entry.url} onOpened={keepKeyboard} />}
      </li>
    );
  }

  function renderPreview({ entry, document: page, error }: Preview) {
    return (
      <>
        <div className="flex h-8 shrink-0 items-center gap-1.5 border-b border-border px-2">
          <Tooltip>
            <TooltipTrigger
              render={<button type="button" aria-label="Back" onClick={closePreview} className={ICON_BUTTON} />}
            >
              <ArrowLeft size={13} />
            </TooltipTrigger>
            <TooltipContent side="bottom">Back</TooltipContent>
          </Tooltip>
          <span className="min-w-0 flex-1 truncate text-[11px] font-medium">{entry.title}</span>
          {entry.url && <OpenButton title={entry.title} url={entry.url} onOpened={keepKeyboard} />}
        </div>
        <p className="shrink-0 border-b border-border px-3 py-1 text-[10px] text-muted-foreground">
          Scripts, fonts, media and remote content are off. Open the link for the live page.
        </p>
        {error ? (
          <Message text={error} />
        ) : page === null ? (
          <Loading />
        ) : (
          <div className="min-h-0 flex-1">
            <iframe
              title={entry.title}
              sandbox=""
              srcDoc={page}
              // Without its own layer, WebKitGTK sometimes leaves dark tiles where the page has no background.
              className="h-full w-full border-0 bg-white will-change-transform"
              // A focused frame swallows every key, so leaving it hands the keyboard back.
              onMouseLeave={(e) => {
                if (document.activeElement !== e.currentTarget) return;
                e.currentTarget.blur();
                rootRef.current?.focus({ preventScroll: true });
              }}
            />
          </div>
        )}
      </>
    );
  }

  return (
    <TooltipProvider delay={0}>
      <div ref={rootRef} tabIndex={-1} className="flex h-full flex-col bg-card text-foreground outline-none">
        {preview === null && <GalleryHeader onOpened={keepKeyboard} />}
        {renderBody()}
        {isClaude && (preview !== null || entries.length > 0) && <PanelHintFooter hints={preview ? PREVIEW_HINTS : LIST_HINTS} />}
      </div>
    </TooltipProvider>
  );
}

function OpenButton({ title, url, onOpened }: { title: string; url: string; onOpened: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            tabIndex={-1}
            aria-label={`Open ${title} in browser`}
            onClick={() => {
              openLink(url);
              // A button that keeps the focus would open this link again on Enter.
              onOpened();
            }}
            className={ICON_BUTTON}
          />
        }
      >
        <ExternalLink size={12} />
      </TooltipTrigger>
      <TooltipContent side="left">Open in browser (O)</TooltipContent>
    </Tooltip>
  );
}
