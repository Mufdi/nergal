import { useState, useEffect, useCallback } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { invoke, subscribe } from "@/lib/tauri";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { activeSessionIdAtom } from "@/stores/workspace";
import { heldPaths, withHeld } from "@/components/spec/heldChange";
import { heldArtifactsAtom } from "@/stores/savedDocs";
import { openTabAction } from "@/stores/rightPanel";
import { ClipboardList, Archive, ChevronRight, ChevronDown, BookOpen } from "lucide-react";

interface SpecEntry {
  name: string;
  path: string;
}

interface OpenSpecChange {
  name: string;
  status: string;
  created: string;
  artifacts: string[];
  specs: SpecEntry[];
}

export function SpecListView() {
  const sessionId = useAtomValue(activeSessionIdAtom);
  const openTab = useSetAtom(openTabAction);
  const held = useAtomValue(heldArtifactsAtom);
  const [listed, setChanges] = useState<OpenSpecChange[]>([]);
  const [loading, setLoading] = useState(true);

  const refresh = useCallback(() => {
    if (!sessionId) return;
    setLoading(true);
    invoke<OpenSpecChange[]>("list_openspec_changes", { sessionId })
      .then(setChanges)
      .catch(() => setChanges([]))
      .finally(() => setLoading(false));
  }, [sessionId]);

  // Refresh on mount, on openspec:changed (watcher), and on files:modified (hook)
  useEffect(() => {
    refresh();
    // Point the file watcher at this session's resolved openspec dir so
    // openspec:changed fires for overrides that live outside the repo.
    if (sessionId) {
      invoke("watch_openspec_for_session", { sessionId }).catch(() => {});
    }
    const unlistenChanged = subscribe("openspec:changed", () => refresh());
    const unlistenModified = subscribe<{ path: string }>("files:modified", (payload) => {
      if (payload.path.includes("/openspec/")) refresh();
    });

    return () => { unlistenChanged(); unlistenModified(); };
  }, [refresh]);

  function handleClick(change: OpenSpecChange) {
    // Don't bake sessionId into tab.data — SpecContentWrapper reads the live
    // active session so the panel follows worktree switches (BUG-03 strict).
    openTab({
      tab: {
        id: `spec-${change.name}`,
        type: "spec",
        label: change.name === "_master" ? "Specs" : change.name,
        data: { changeName: change.name },
      },
    });
  }

  if (loading) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 px-6">
        <ProgressBar className="max-w-32" />
        <span className="text-[11px] text-muted-foreground">Loading...</span>
      </div>
    );
  }

  const lost = [...new Set(held.filter((h) => h.sessionId === sessionId).map((h) => h.changeName))]
    .filter((name) => !listed.some((change) => change.name === name))
    .map((name) => withHeld(null, name, heldPaths(held, sessionId ?? "", name)) as OpenSpecChange);
  const changes = [...listed, ...lost];

  if (changes.length === 0) {
    return (
      <div className="flex h-full items-center justify-center">
        <span className="text-[11px] text-muted-foreground">No OpenSpec changes</span>
      </div>
    );
  }

  const master = changes.filter((c) => c.status === "master");
  const active = changes.filter((c) => c.status === "active");
  const archived = changes.filter((c) => c.status === "archived");

  return (
    <div className="flex flex-col py-1">
      {master.length > 0 && (
        <>
          <div className="px-3 py-1.5">
            <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Specs
            </span>
          </div>
          {master.map((change) => (
            <ChangeItem key={change.name} change={change} onClick={handleClick} />
          ))}
        </>
      )}
      {active.length > 0 && (
        <>
          <div className="px-3 py-1.5">
            <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Active
            </span>
          </div>
          {active.map((change) => (
            <ChangeItem key={change.name} change={change} onClick={handleClick} />
          ))}
        </>
      )}
      {archived.length > 0 && (
        <>
          <div className="px-3 py-1.5 mt-1">
            <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
              Archived
            </span>
          </div>
          {archived.map((change) => (
            <ChangeItem key={change.name} change={change} onClick={handleClick} />
          ))}
        </>
      )}
    </div>
  );
}

function ChangeItem({
  change,
  onClick,
}: {
  change: OpenSpecChange;
  onClick: (c: OpenSpecChange) => void;
}) {
  const [expanded, setExpanded] = useState(false);
  const openTab = useSetAtom(openTabAction);

  const isMaster = change.status === "master";
  const Icon = change.status === "archived"
    ? Archive
    : isMaster
      ? BookOpen
      : ClipboardList;
  const hasSpecs = change.specs.length > 0;
  const displayName = isMaster ? "Consolidated" : change.name;

  function handleSpecClick(spec: SpecEntry) {
    openTab({
      tab: {
        id: `spec-${change.name}-${spec.name}`,
        type: "spec",
        label: spec.name,
        data: { changeName: change.name, specPath: spec.path },
      },
    });
  }

  function handleItemClick() {
    if (isMaster && hasSpecs) {
      setExpanded(!expanded);
    } else {
      onClick(change);
    }
  }

  return (
    <div>
      <button
        data-nav-item
        data-nav-expanded={hasSpecs ? (expanded ? "true" : "false") : undefined}
        onClick={handleItemClick}
        className="flex w-full items-center gap-1.5 px-2 py-1.5 text-left hover:bg-secondary/50 transition-colors"
      >
        {hasSpecs ? (
          <span
            data-nav-chevron
            onClick={(e) => { e.stopPropagation(); setExpanded(!expanded); }}
            className="flex size-4 shrink-0 items-center justify-center text-muted-foreground/60"
          >
            {expanded ? <ChevronDown size={10} /> : <ChevronRight size={10} />}
          </span>
        ) : (
          <span className="w-4 shrink-0" />
        )}
        <Icon size={12} className="shrink-0 text-muted-foreground" />
        <span className="truncate text-[11px] text-foreground">{displayName}</span>
        {change.specs.length > 0 && (
          <span className="ml-auto shrink-0 text-[10px] text-muted-foreground/60">{change.specs.length}</span>
        )}
      </button>
      {expanded && hasSpecs && (
        <div className="ml-6 border-l border-border/30 pl-1">
          {change.specs.map((spec) => (
            <button
              key={spec.path}
              data-nav-item
              onClick={() => handleSpecClick(spec)}
              className="flex w-full items-center gap-1.5 px-2 py-1 text-left transition-colors hover:bg-secondary/50"
            >
              <ClipboardList size={10} className="shrink-0 text-muted-foreground/60" />
              <span className="truncate text-[10px] text-foreground/80">{spec.name}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
