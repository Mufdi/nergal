import { useLayoutEffect, useRef, type RefObject } from "react";
import { useAtomValue } from "jotai";
import { MenuContent, MenuItem } from "@/components/ui/dropdown-menu";
import { paneIndexOf, sessionPaneCount } from "@/lib/paneLayout";
import { MENU_LABELS, sessionMenuItems, type SessionMenuItemId } from "@/lib/sessionOpenIntent";
import { paneLayoutAtom, type Session } from "@/stores/workspace";

type Surface = "sidebar" | "topbar";

const OWNS_FOCUS: ReadonlySet<SessionMenuItemId | null> = new Set(["rename", "delete", "open-beside"]);

interface UseSessionMenuOptions {
  session: Session;
  surface: Surface;
  canDelete: boolean;
  rowRef?: RefObject<HTMLElement | null>;
  onOpenBeside: () => void;
  onMoveToTab: () => void;
  onRename?: () => void;
  onDelete?: () => void;
  onCloseTab?: () => void;
  onOpenChange?: (open: boolean) => void;
  onClosed?: () => void;
}

export function useSessionMenu(options: UseSessionMenuOptions) {
  const layout = useAtomValue(paneLayoutAtom);
  const pickedRef = useRef<SessionMenuItemId | null>(null);
  const optionsRef = useRef(options);
  useLayoutEffect(() => {
    optionsRef.current = options;
  });

  const items = sessionMenuItems({
    surface: options.surface,
    inPane: paneIndexOf(layout, options.session.id) >= 0,
    paneCount: sessionPaneCount(layout),
    completed: options.session.status === "completed",
    canDelete: options.canDelete,
  });

  function onOpenChange(open: boolean) {
    // finalFocus reads the picked id after onOpenChangeComplete(false), so only a new open clears it.
    if (open) pickedRef.current = null;
    optionsRef.current.onOpenChange?.(open);
  }

  function onOpenChangeComplete(open: boolean) {
    if (open) return;
    const current = optionsRef.current;
    const picked = pickedRef.current;
    // Base UI returns focus in a microtask after this callback; focusing the row first keeps it out of the closing popup.
    if (current.surface === "sidebar") current.rowRef?.current?.focus();
    if (picked) {
      const run = {
        "open-beside": current.onOpenBeside,
        "move-to-tab": current.onMoveToTab,
        rename: current.onRename,
        delete: current.onDelete,
        "close-tab": current.onCloseTab,
      }[picked];
      run?.();
    }
    current.onClosed?.();
  }

  const finalFocus =
    options.surface === "sidebar"
      ? () => (OWNS_FOCUS.has(pickedRef.current) ? false : (options.rowRef?.current ?? false))
      : false;

  return { items, pickedRef, rootProps: { onOpenChange, onOpenChangeComplete }, finalFocus };
}

export type SessionMenuState = ReturnType<typeof useSessionMenu>;

export function SessionMenu({ menu }: { menu: SessionMenuState }) {
  return (
    <MenuContent finalFocus={menu.finalFocus}>
      {menu.items.map((id) => (
        <MenuItem
          key={id}
          destructive={id === "delete"}
          onClick={() => {
            menu.pickedRef.current = id;
          }}
        >
          <span className="flex-1">{MENU_LABELS[id]}</span>
          {id === "open-beside" && <span className="text-[10px] text-muted-foreground">Ctrl+click</span>}
        </MenuItem>
      ))}
    </MenuContent>
  );
}
