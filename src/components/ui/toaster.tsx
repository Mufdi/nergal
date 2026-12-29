import { useEffect, useRef, type ReactNode } from "react";
import { Toast } from "@base-ui/react/toast";
import { CircleCheck, CircleX, Info, XIcon } from "lucide-react";
import type { ToasterPosition } from "@/lib/browser/toasterPosition";
import { setRegionFocused, setToasterReady, toastManager } from "@/stores/toast";
import { cn } from "@/lib/utils";

const ICONS: Record<string, { Icon: typeof Info; className: string }> = {
  success: { Icon: CircleCheck, className: "text-green-500" },
  error: { Icon: CircleX, className: "text-destructive" },
  info: { Icon: Info, className: "text-primary" },
};

const FOCUS_RING = "outline-none focus:ring-2 focus:ring-inset focus:ring-ring";

export function Toaster({
  position,
  accentBorder,
  children,
}: {
  position: ToasterPosition;
  accentBorder: boolean;
  children?: ReactNode;
}) {
  // Must be the effect of the provider's parent: the provider subscribes in its own effect, which
  // runs after those of its children and before this one.
  useEffect(() => {
    setToasterReady(true);
    return () => setToasterReady(false);
  }, []);
  return (
    <Toast.Provider toastManager={toastManager} timeout={6000} limit={Infinity}>
      {/* No gap: the region stays mounted when empty. The classes alone change with the corner, so
          a move never remounts the card and loses its draft. Absolute and without a level: a level
          here, or `fixed`, would tie the toasts and the card together, and a dialog opens between them. */}
      <div
        className={cn(
          "pointer-events-none absolute flex max-h-[calc(100vh-3.5rem)]",
          // A top stack starts below the top bar, which holds the window buttons.
          position.startsWith("top") ? "top-11 flex-col-reverse" : "bottom-3 flex-col",
          position.endsWith("left") ? "left-3 items-start" : "right-3 items-end",
        )}
      >
        <ToastRegion accentBorder={accentBorder} />
        {children}
      </div>
    </Toast.Provider>
  );
}

function ToastRegion({ accentBorder }: { accentBorder: boolean }) {
  const { toasts } = Toast.useToastManager();
  const region = useRef<HTMLDivElement>(null);

  // WebKitGTK does not reliably fire blur when the focused element is removed.
  useEffect(() => {
    setRegionFocused(region.current?.contains(document.activeElement) ?? false);
  }, [toasts]);

  return (
    <div
      ref={region}
      data-toast-region
      data-native-tab
      className="pointer-events-auto z-[60] flex min-h-0 w-88 max-w-[calc(100vw-1.5rem)] flex-col"
      // A press that took the focus would stop the countdowns and swallow every shortcut.
      onMouseDown={(event) => event.preventDefault()}
      onFocus={() => setRegionFocused(true)}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setRegionFocused(false);
      }}
    >
      {/* Reversed column: the newest toast comes first in Tab order, sits at the bottom and is in view. */}
      <Toast.Viewport
        className={cn("flex min-h-0 flex-col-reverse gap-1.5 overflow-y-auto rounded-lg", FOCUS_RING, toasts.length > 0 && "p-1")}
      >
        {toasts.map((toast) => {
          const { Icon, className } = ICONS[toast.type ?? "info"] ?? ICONS.info;
          return (
            <Toast.Root
              key={toast.id}
              toast={toast}
              // A drag would otherwise dismiss the toast and its action.
              swipeDirection={[]}
              data-toast-id={toast.id}
              // The library's dialog role would make every dialog check count a toast.
              role="group"
              aria-modal={undefined}
              inert={toast.transitionStatus === "ending" || undefined}
              className={cn(
                "nergal-toast flex w-full shrink-0 items-start gap-2 rounded-lg bg-popover p-2.5 text-popover-foreground shadow-lg",
                accentBorder ? "border-2 border-primary" : "border border-border",
                FOCUS_RING,
              )}
            >
              <Icon className={cn("mt-px size-3.5 shrink-0", className)} />
              <div className="min-w-0 flex-1 [overflow-wrap:anywhere]">
                {/* The type icon is hidden from assistive technology and titles stay as written. */}
                {toast.type === "error" && <span className="sr-only">Error: </span>}
                <Toast.Title className="text-xs font-medium" />
                {/* tabIndex keeps the scroller out of the Tab order in engines that would focus it. */}
                <Toast.Description
                  tabIndex={-1}
                  data-toast-description
                  className="mt-0.5 max-h-[8lh] overflow-y-auto whitespace-pre-line text-[11px] text-popover-foreground/75"
                />
                <Toast.Action
                  data-toast-action
                  className={cn(
                    "mt-1.5 rounded-md border border-border px-2 py-0.5 text-[11px] font-medium hover:bg-muted",
                    FOCUS_RING,
                  )}
                />
              </div>
              <Toast.Close
                aria-label="Close notification"
                aria-hidden={false}
                className={cn(
                  "-m-[3px] shrink-0 rounded-md p-[5px] text-popover-foreground/75 hover:bg-muted hover:text-foreground",
                  FOCUS_RING,
                )}
              >
                <XIcon className="size-3.5" />
              </Toast.Close>
            </Toast.Root>
          );
        })}
      </Toast.Viewport>
    </div>
  );
}
