import { useMemo, useRef, useState } from "react";
import { useAtomValue } from "jotai";
import {
  CircleDot,
  GitBranch,
  MessageSquare,
  Columns2,
  Pencil,
  PanelTop,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import {
  Tooltip,
  TooltipTrigger,
  TooltipContent,
  TooltipProvider,
} from "@/components/ui/tooltip";
import { ContextMenuRoot, ContextMenuTrigger } from "@/components/ui/dropdown-menu";
import { paneIndexOf, sessionPaneCount } from "@/lib/paneLayout";
import { paneLayoutAtom, sessionNameMapAtom, type Session, type Workspace } from "@/stores/workspace";
import { openPlacement, sessionQuickAction } from "@/lib/sessionOpenIntent";
import { SessionMenu, useSessionMenu } from "./SessionMenu";
import { canDeleteSession } from "@/lib/sessionDelete";
import { gitInfoMapAtom } from "@/stores/git";
import { pendingAsksAtom, pendingAttentionAtom } from "@/stores/askUser";
import { programStatusMapAtom } from "@/stores/programStatus";
import { isAwaitingSession } from "@/lib/sessionIndicatorState";
import { crossSessionBlinkAtom, crossSessionConversationsAtom } from "@/stores/crossSession";
import { NEUTRAL_SESSION_COLOR, sessionColorMapAtom } from "@/stores/sessionColors";
import { bellGlowActive, terminalBellAtom } from "@/stores/terminalAlerts";
import { RowProgressBar } from "@/components/terminal/TerminalProgressBar";
import { blinkingKeys, rowConversationIcons, rowGlowColor } from "@/lib/sidebarConversations";
import { SessionIndicator } from "./SessionIndicator";
import claudeIcon from "@/assets/agents/claude.svg";
import codexIcon from "@/assets/agents/codex.png";
import opencodeIcon from "@/assets/agents/opencode.svg";
import piIcon from "@/assets/agents/pi.svg";

const AGENT_ICONS: Record<string, { src: string; label: string }> = {
  "claude-code": { src: claudeIcon, label: "Claude Code" },
  codex: { src: codexIcon, label: "Codex" },
  opencode: { src: opencodeIcon, label: "OpenCode" },
  pi: { src: piIcon, label: "Pi" },
};

interface SessionRowProps {
  session: Session;
  workspace: Workspace;
  isActive: boolean;
  shortcutNumber?: number;
  onSelect: () => void;
  onOpenBeside: () => void;
  onMoveToTab: () => void;
  onRename: (newName: string) => void;
  onDelete: () => void;
}

export function SessionRow({
  session,
  workspace,
  isActive,
  shortcutNumber,
  onSelect,
  onOpenBeside,
  onMoveToTab,
  onRename,
  onDelete,
}: SessionRowProps) {
  const [editing, setEditing] = useState(false);
  const [editName, setEditName] = useState(session.name);
  const [menuOpen, setMenuOpen] = useState(false);
  const rowRef = useRef<HTMLDivElement>(null);
  // Focus returns to this row after the menu closes; the highlight must agree or Enter acts on another row.
  function selectRow() {
    const row = rowRef.current;
    if (!row) return;
    const items = Array.from(document.querySelectorAll<HTMLElement>("[data-focus-zone='sidebar'] [data-nav-item]"));
    const idx = items.indexOf(row);
    if (idx < 0) return;
    for (const item of items) item.removeAttribute("data-nav-selected");
    row.setAttribute("data-nav-selected", "true");
  }
  const menu = useSessionMenu({
    session,
    surface: "sidebar",
    canDelete: canDeleteSession(session, workspace),
    rowRef,
    onOpenBeside,
    onMoveToTab,
    onRename: () => {
      setEditName(session.name);
      setEditing(true);
    },
    onDelete,
    onOpenChange: (open) => {
      if (!open) return;
      setMenuOpen(true);
      selectRow();
    },
    onClosed: () => setMenuOpen(false),
  });
  const layout = useAtomValue(paneLayoutAtom);
  const quickAction = sessionQuickAction({
    inPane: paneIndexOf(layout, session.id) >= 0,
    paneCount: sessionPaneCount(layout),
    completed: session.status === "completed",
  });
  // Mirrors the menu's close path: focus lands on the row before a move so it never falls to body; open-beside hands focus to the new pane.
  function runQuickAction() {
    if (quickAction?.id === "open-beside") {
      onOpenBeside();
      return;
    }
    selectRow();
    rowRef.current?.focus();
    onMoveToTab();
  }
  const gitInfoMap = useAtomValue(gitInfoMapAtom);
  const gitInfo = gitInfoMap[session.id];
  const linesAdded = gitInfo?.lines_added ?? 0;
  const linesRemoved = gitInfo?.lines_removed ?? 0;
  const hasLineChanges = linesAdded > 0 || linesRemoved > 0;
  const isCompleted = session.status === "completed";
  const pendingAsks = useAtomValue(pendingAsksAtom);
  const pendingAttention = useAtomValue(pendingAttentionAtom);
  const programStatus = useAtomValue(programStatusMapAtom);
  const isAwaiting = isAwaitingSession({
    pendingAsk: !!pendingAsks[session.id],
    pendingAttention: !!pendingAttention[session.id],
    root: programStatus[session.id],
  });
  const conversations = useAtomValue(crossSessionConversationsAtom);
  const sessionColors = useAtomValue(sessionColorMapAtom);
  const blinkExpiry = useAtomValue(crossSessionBlinkAtom);
  const sessionNames = useAtomValue(sessionNameMapAtom);
  const conversationIcons = useMemo(() => {
    return rowConversationIcons(
      session.id,
      conversations,
      sessionColors,
      blinkingKeys(blinkExpiry, Date.now()),
      (id) => sessionNames.get(id) ?? id.slice(0, 8),
    );
  }, [session.id, conversations, sessionColors, blinkExpiry, sessionNames]);
  const conversationGlow = useMemo(
    () => rowGlowColor(session.id, conversations, sessionColors, blinkingKeys(blinkExpiry, Date.now())),
    [session.id, conversations, sessionColors, blinkExpiry],
  );
  const bellMap = useAtomValue(terminalBellAtom);
  const glowColor =
    conversationGlow ?? (bellGlowActive(bellMap, session.id, Date.now()) ? NEUTRAL_SESSION_COLOR : null);
  const blinkRing = (blinking: boolean) =>
    blinking ? (isAwaiting ? "ring-1 ring-primary" : "ring-1 ring-primary motion-safe:animate-pulse") : "";

  function handleRenameSubmit() {
    const trimmed = editName.trim();
    if (trimmed && trimmed !== session.name) {
      onRename(trimmed);
    }
    setEditing(false);
  }

  const rowElement = (
    <div
      ref={rowRef}
      role="button"
      tabIndex={0}
      data-nav-item
      data-session-id={session.id}
      onClick={(e) => {
        if (!e.currentTarget.contains(e.target as Node)) return;
        if (openPlacement(e) === "beside") onOpenBeside();
        else onSelect();
      }}
      className={`group relative isolate flex w-full items-center gap-1.5 ${shortcutNumber != null ? "pl-3" : "pl-7"} pr-3 py-1 text-left transition-colors cursor-pointer ${
        isActive
          ? "bg-secondary/60 text-foreground shadow-[inset_2px_0_0_0_var(--color-primary)]"
          : "hover:bg-secondary/60 hover:text-foreground text-foreground/70"
      } ${isCompleted ? "opacity-50" : ""} ${isAwaiting ? "nergal-ask-pending" : ""}`}
    />
  );

  return (
    <ContextMenuRoot {...menu.rootProps}>
    <ContextMenuTrigger render={rowElement}>
      {glowColor && (
        <span
          aria-hidden="true"
          data-session-glow
          className={`pointer-events-none absolute inset-0 -z-10 rounded-sm ring-1 ring-inset ring-current ${glowColor.text} ${glowColor.bubble} motion-safe:animate-pulse`}
        />
      )}
      <RowProgressBar ownerId={session.id} className="absolute inset-x-0 bottom-0" />
      {shortcutNumber != null && (
        <Tooltip>
          <TooltipTrigger render={<span className="flex size-4 shrink-0 items-center justify-center rounded-sm bg-muted/50 text-[9px] font-medium tabular-nums text-muted-foreground" />}>
            {shortcutNumber}
          </TooltipTrigger>
          <TooltipContent side="top" className="text-[10px]">Ctrl+{shortcutNumber}</TooltipContent>
        </Tooltip>
      )}
      {(() => {
        const agent = AGENT_ICONS[session.agent_id ?? "claude-code"];
        if (!agent) return null;
        return (
          <Tooltip>
            <TooltipTrigger render={<span className="inline-flex shrink-0" />}>
              <img
                src={agent.src}
                alt={agent.label}
                className="size-3.5 shrink-0"
                draggable={false}
              />
            </TooltipTrigger>
            <TooltipContent side="top" className="text-[10px]">{agent.label}</TooltipContent>
          </Tooltip>
        );
      })()}
      <SessionIndicator sessionId={session.id} sessionStatus={session.status} size="sm" />

      {conversationIcons.icons.length > 0 && (
        <span className="flex shrink-0 items-center gap-0.5">
          {conversationIcons.icons.map((icon) => {
            const tip =
              icon.unread > 0
                ? `${icon.label}: ${icon.unread} unread message${icon.unread > 1 ? "s" : ""}`
                : `Conversation with ${icon.label}`;
            return (
              <Tooltip key={icon.key}>
                <TooltipTrigger
                  render={
                    <span
                      role="img"
                      aria-label={tip}
                      className={`flex shrink-0 items-center gap-px rounded-full px-0.5 py-px ${icon.color.text} ${blinkRing(icon.blinking)}`}
                    />
                  }
                >
                  <MessageSquare className={`size-2.5 ${icon.dimmed ? "opacity-40" : ""}`} />
                  {icon.unread > 0 && (
                    <span className="text-[9px] font-semibold leading-none tabular-nums">{icon.unread}</span>
                  )}
                </TooltipTrigger>
                <TooltipContent side="top" className="text-[10px]">{tip}</TooltipContent>
              </Tooltip>
            );
          })}
          {conversationIcons.overflow > 0 && (
            <span
              role="img"
              className={`rounded-full px-0.5 text-[9px] leading-none tabular-nums text-muted-foreground ${blinkRing(conversationIcons.overflowBlinking === true)}`}
              aria-label={`${conversationIcons.overflow} more conversations`}
            >
              +{conversationIcons.overflow}
            </span>
          )}
        </span>
      )}

      {editing ? (
        <input
          type="text"
          value={editName}
          onChange={(e) => setEditName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") handleRenameSubmit();
            if (e.key === "Escape") setEditing(false);
            e.stopPropagation();
          }}
          onBlur={handleRenameSubmit}
          onClick={(e) => e.stopPropagation()}
          className="flex-1 h-4 bg-transparent border-b border-border text-[11px] text-foreground outline-none"
          autoFocus
        />
      ) : (
        <TooltipProvider delay={0}>
          <Tooltip>
            <TooltipTrigger render={<span className="flex-1 truncate text-[11px]" />}>
              {session.name}
            </TooltipTrigger>
            <TooltipContent side="right" className="text-[10px]">
              {session.name}
            </TooltipContent>
          </Tooltip>
        </TooltipProvider>
      )}

      <span data-row-meta className={`shrink-0 flex items-center gap-1.5 text-[10px] tabular-nums ${menuOpen ? "hidden" : "group-hover:hidden"}`}>
        {hasLineChanges && (
          <span className="flex items-center gap-1">
            <span className="text-green-500">+{compactCount(linesAdded)}</span>
            <span className="text-red-500">-{compactCount(linesRemoved)}</span>
          </span>
        )}
        {!hasLineChanges && (
          <span className="text-muted-foreground/50">{formatAge(session.updated_at)}</span>
        )}
      </span>

      <span className={`shrink-0 items-center gap-0.5 ${menuOpen ? "flex" : "hidden group-hover:flex"}`}>
        {quickAction && (
          <Tooltip>
            <TooltipTrigger>
              <span
                role="button"
                tabIndex={0}
                aria-label={quickAction.label}
                onClick={(e) => { e.stopPropagation(); runQuickAction(); }}
                className="flex size-4 items-center justify-center text-muted-foreground hover:text-foreground transition-colors"
              >
                {quickAction.id === "open-beside" ? <Columns2 className="size-2.5" /> : <PanelTop className="size-2.5" />}
              </span>
            </TooltipTrigger>
            <TooltipContent side="top" className="text-[10px]">{quickAction.label}</TooltipContent>
          </Tooltip>
        )}
        <Tooltip>
          <TooltipTrigger>
            <span
              role="button"
              tabIndex={0}
              aria-label="Rename"
              onClick={(e) => { e.stopPropagation(); setEditName(session.name); setEditing(true); }}
              className="flex size-4 items-center justify-center text-muted-foreground hover:text-foreground transition-colors"
            >
              <Pencil className="size-2.5" />
            </span>
          </TooltipTrigger>
          <TooltipContent side="top" className="text-[10px]">Rename</TooltipContent>
        </Tooltip>
        {canDeleteSession(session, workspace) && (
          <Tooltip>
            <TooltipTrigger>
              <span
                role="button"
                tabIndex={0}
                aria-label="Delete"
                onClick={(e) => { e.stopPropagation(); onDelete(); }}
                className="flex size-4 items-center justify-center text-muted-foreground hover:text-foreground transition-colors"
              >
                <Trash2 className="size-2.5" />
              </span>
            </TooltipTrigger>
            <TooltipContent side="top" className="text-[10px]">Delete</TooltipContent>
          </Tooltip>
        )}
      </span>

      {session.worktree_pending_delete && (
        <Tooltip>
          <TooltipTrigger render={<span className="inline-flex shrink-0" />}>
            <TriangleAlert aria-hidden="true" className="size-3 text-yellow-500" />
            <span className="sr-only">Worktree partly deleted</span>
          </TooltipTrigger>
          <TooltipContent side="top" className="text-[10px]">
            Worktree partly deleted: delete the session to finish
          </TooltipContent>
        </Tooltip>
      )}
      {session.worktree_path !== null ? (
        <GitBranch className="size-3 shrink-0 text-muted-foreground/40" />
      ) : (
        <CircleDot className="size-3 shrink-0 text-muted-foreground/40" />
      )}
    </ContextMenuTrigger>
    <SessionMenu menu={menu} />
    </ContextMenuRoot>
  );
}

function formatAge(timestamp: number): string {
  const delta = Math.floor(Date.now() / 1000 - timestamp);
  if (delta < 60) return "now";
  if (delta < 3600) return `${Math.floor(delta / 60)}m`;
  if (delta < 86400) return `${Math.floor(delta / 3600)}h`;
  return `${Math.floor(delta / 86400)}d`;
}

function compactCount(n: number): string {
  if (n < 1000) return n.toString();
  if (n < 10000) return `${(n / 1000).toFixed(1).replace(/\.0$/, "")}k`;
  return `${Math.floor(n / 1000)}k`;
}
