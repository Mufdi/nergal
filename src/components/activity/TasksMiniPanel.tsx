import { useRef } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { activeSessionTasksAtom, clearCompletedTasksAtom, clearAllTasksAtom, removeTaskAtom } from "@/stores/tasks";
import { confirm } from "@/lib/confirm";
import type { Task } from "@/lib/types";
import { Trash2, ListX, CheckCircle2, Circle } from "lucide-react";
import { PulseDots } from "@/components/ui/PulseDots";
import { Kbd } from "@/components/ui/kbd";
import { RowTooltip } from "@/components/ui/row-tooltip";
import { resolvedShortcutsAtom } from "@/stores/shortcuts";
import { chordHintKeys } from "@/lib/sidebarHints";

const STATUS_ICON: Record<string, typeof Circle> = {
  pending: Circle,
  completed: CheckCircle2,
};

const STATUS_COLOR: Record<string, string> = {
  pending: "text-muted-foreground",
  in_progress: "text-primary",
  completed: "text-green-500",
};

export function TasksMiniPanel() {
  const tasks = useAtomValue(activeSessionTasksAtom);
  return tasks.length === 0 ? null : <TaskList tasks={tasks} />;
}

/// The drawer's keys are dead while the focus is on <body>, where it lands if the focused element
/// unmounts.
export function keepFocusInDrawer(leaving: HTMLElement | null): void {
  if (!leaving?.contains(document.activeElement)) return;
  leaving.closest<HTMLElement>("[data-focus-zone='activity']")?.focus({ preventScroll: true });
}

// Its own component so the tooltip listeners attach together with the element they watch.
function TaskList({ tasks }: { tasks: Task[] }) {
  const shortcuts = useAtomValue(resolvedShortcutsAtom);
  const clearCompleted = useSetAtom(clearCompletedTasksAtom);
  const clearAll = useSetAtom(clearAllTasksAtom);
  const removeTask = useSetAtom(removeTaskAtom);
  const panelRef = useRef<HTMLElement>(null);

  async function handleDeleteAll() {
    const drawer = panelRef.current?.closest<HTMLElement>("[data-focus-zone='activity']");
    drawer?.focus({ preventScroll: true });
    const answer = confirm({
      title: "Delete all tasks?",
      body: "Every task for this session will be removed, including ones the agent still tracks.",
      destructive: true,
      confirmLabel: "Delete all",
    });
    // The dialog gives the focus back to the first tabbable child of the drawer and not to the
    // drawer itself: that child clears the timeline, and Space would press it.
    drawer?.addEventListener("focusin", () => drawer.focus({ preventScroll: true }), { once: true });
    if (await answer) clearAll();
  }

  const hasCompleted = tasks.some((t) => t.status === "completed");
  const clearHintKeys = chordHintKeys(shortcuts, "clear-completed-tasks");
  const activeCount = tasks.filter((t) => t.status !== "completed").length;

  return (
    <section
      ref={panelRef}
      aria-label="Tasks"
      data-nav-list="tasks"
      className="@container flex min-h-0 w-64 max-w-[40%] shrink-0 flex-col border-r border-border/30"
    >
      <div className="flex shrink-0 items-center gap-1.5 px-3 py-1">
        <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
          Tasks
        </span>
        <span className="ml-auto text-[10px] text-muted-foreground">
          {activeCount > 0 ? activeCount : tasks.length}
        </span>
        {hasCompleted && clearHintKeys.length > 0 && (
          <span aria-hidden="true" className="ml-1 hidden items-center gap-0.5 @[240px]:inline-flex">
            {clearHintKeys.map((k) => (
              <Kbd key={k} keys={k} size="sm" />
            ))}
          </span>
        )}
        {hasCompleted && (
          <button
            type="button"
            onClick={() => {
              keepFocusInDrawer(panelRef.current);
              clearCompleted();
            }}
            className="rounded p-0.5 text-muted-foreground hover:text-foreground"
            aria-label="Clear completed"
            data-tip="Clear completed"
          >
            <Trash2 className="size-3" />
          </button>
        )}
        <button
          type="button"
          onClick={() => void handleDeleteAll()}
          className="rounded p-0.5 text-muted-foreground hover:text-destructive"
          aria-label="Delete all tasks"
          data-tip="Delete all tasks"
        >
          <ListX className="size-3" />
        </button>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-1">
        {tasks.map((task) => {
          const Icon = STATUS_ICON[task.status] ?? Circle;
          const color = STATUS_COLOR[task.status] ?? "text-muted-foreground";
          return (
            <div
              key={task.id}
              data-nav-item
              data-task-id={task.id}
              className="group flex items-center gap-2 rounded px-2 py-1 hover:bg-secondary/30"
            >
              {task.status === "in_progress" ? (
                <PulseDots count={1} className={`flex-shrink-0 ${color}`} dotClassName="size-2" />
              ) : (
                <Icon className={`size-3 flex-shrink-0 ${color}`} />
              )}
              <span
                data-tip={task.subject}
                className={`min-w-0 flex-1 truncate text-xs ${task.status === "completed" ? "text-muted-foreground line-through" : "text-foreground"}`}
              >
                {task.subject}
              </span>
              <button
                type="button"
                aria-label="Delete"
                onClick={(e) => {
                  keepFocusInDrawer(e.currentTarget.parentElement);
                  removeTask(task.id);
                }}
                className="hidden size-4 shrink-0 items-center justify-center rounded text-muted-foreground/70 hover:bg-secondary hover:text-foreground transition-colors group-hover:flex"
              >
                <Trash2 className="size-2.5" />
              </button>
            </div>
          );
        })}
      </div>
      <RowTooltip scope={panelRef} />
    </section>
  );
}
