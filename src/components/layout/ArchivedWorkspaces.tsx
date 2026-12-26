import { useEffect, useState } from "react";
import { useAtomValue } from "jotai";
import { ArchiveRestore, ChevronRight } from "lucide-react";
import { archivedWorkspacesAtom, loadArchivedWorkspaces, restoreWorkspace } from "@/stores/workspaceArchive";

export function ArchivedWorkspaces() {
  const archived = useAtomValue(archivedWorkspacesAtom);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    void loadArchivedWorkspaces();
  }, []);

  if (archived.length === 0) return null;

  return (
    <div className="pt-1">
      <button
        type="button"
        data-nav-item
        data-nav-expanded={open ? "true" : "false"}
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="flex w-full items-center gap-1.5 px-3 py-1 text-left text-[10px] font-medium uppercase tracking-wider text-muted-foreground hover:bg-secondary/40 transition-colors"
      >
        <ChevronRight className={`size-2.5 shrink-0 transition-transform ${open ? "rotate-90" : ""}`} />
        Archived ({archived.length})
      </button>
      {open &&
        archived.map((ws) => (
          <button
            key={ws.id}
            type="button"
            data-nav-item
            aria-label={`Restore ${ws.name}`}
            onClick={() => void restoreWorkspace(ws.id)}
            className="group flex w-full items-center gap-1.5 py-1 pl-7 pr-3 text-left text-muted-foreground hover:bg-secondary/40 hover:text-foreground transition-colors"
          >
            <span className="flex-1 truncate text-[11px]">{ws.name}</span>
            <ArchiveRestore className="size-3 shrink-0 opacity-0 group-hover:opacity-100 group-data-[nav-selected=true]:opacity-100 group-focus-visible:opacity-100" />
          </button>
        ))}
    </div>
  );
}
