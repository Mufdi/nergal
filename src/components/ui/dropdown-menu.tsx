"use client";

import type { ComponentProps } from "react";
import { ContextMenu as ContextMenuPrimitive } from "@base-ui/react/context-menu";
import { Menu as MenuPrimitive } from "@base-ui/react/menu";

import { cn } from "@/lib/utils";

export const MenuRoot = MenuPrimitive.Root;
export const MenuTrigger = MenuPrimitive.Trigger;
export const ContextMenuRoot = ContextMenuPrimitive.Root;
export const ContextMenuTrigger = ContextMenuPrimitive.Trigger;

type MenuContentProps = ComponentProps<typeof MenuPrimitive.Popup> & {
  align?: ComponentProps<typeof MenuPrimitive.Positioner>["align"];
};

export function MenuContent({ className, align, onContextMenu, ...props }: MenuContentProps) {
  return (
    <MenuPrimitive.Portal>
      <MenuPrimitive.Positioner sideOffset={4} align={align} className="z-[60] outline-none">
        <MenuPrimitive.Popup
          data-slot="menu-content"
          className={cn(
            "min-w-36 rounded-md border border-border bg-card py-1 shadow-lg outline-none",
            "data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95",
            "data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95",
            className,
          )}
          onContextMenu={(e) => {
            // React events bubble through the portal into a row's ContextMenuTrigger and would open a second menu.
            e.stopPropagation();
            onContextMenu?.(e);
          }}
          {...props}
        />
      </MenuPrimitive.Positioner>
    </MenuPrimitive.Portal>
  );
}

type MenuItemProps = ComponentProps<typeof MenuPrimitive.Item> & { destructive?: boolean };

export function MenuItem({ className, destructive, ...props }: MenuItemProps) {
  return (
    <MenuPrimitive.Item
      data-slot="menu-item"
      className={cn(
        "flex cursor-pointer select-none items-center gap-2 px-2 py-1 text-[11px] outline-none",
        "data-highlighted:bg-secondary data-highlighted:text-foreground",
        destructive ? "text-red-400" : "text-foreground/80",
        className,
      )}
      {...props}
    />
  );
}

export function MenuSeparator({ className, ...props }: ComponentProps<typeof MenuPrimitive.Separator>) {
  return (
    <MenuPrimitive.Separator
      data-slot="menu-separator"
      className={cn("my-1 h-px bg-border", className)}
      {...props}
    />
  );
}
