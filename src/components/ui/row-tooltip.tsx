import { useEffect, useState, type RefObject } from "react";
import { Tooltip, TooltipContent } from "@/components/ui/tooltip";

/// One tooltip for every `data-tip` element under `scope`. A Base UI tooltip per
/// element costs about 50 KB of heap, so a list of 200 rows with ten each holds
/// over 100 MB and pushes WebKit towards the kernel's limit of memory maps.
export function RowTooltip({ scope }: { scope: RefObject<HTMLElement | null> }) {
  const [open, setOpen] = useState(false);
  // Kept after closing, so the popup does not go blank while it fades out.
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);

  useEffect(() => {
    const root = scope.current;
    if (!root) return;
    function onOver(e: PointerEvent) {
      if (e.pointerType === "touch") return;
      const tip = (e.target as Element).closest<HTMLElement>("[data-tip]");
      if (tip) setAnchor(tip);
      setOpen(tip !== null);
    }
    const close = () => setOpen(false);
    root.addEventListener("pointerover", onOver);
    root.addEventListener("pointerleave", close);
    root.addEventListener("pointerdown", close);
    return () => {
      root.removeEventListener("pointerover", onOver);
      root.removeEventListener("pointerleave", close);
      root.removeEventListener("pointerdown", close);
    };
  }, [scope]);

  return (
    <Tooltip open={open} onOpenChange={setOpen}>
      <TooltipContent anchor={anchor} side="bottom" className="text-[10px]">
        {anchor?.dataset.tip}
      </TooltipContent>
    </Tooltip>
  );
}
