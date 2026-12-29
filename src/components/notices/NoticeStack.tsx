import { useAtomValue } from "jotai";
import { Toaster } from "@/components/ui/toaster";
import { WorktreeGate } from "@/components/worktree/WorktreeGate";
import { toasterPosition } from "@/lib/browser/toasterPosition";
import { browserChildVisibleAtom } from "@/stores/browser";
import { configAtom } from "@/stores/config";

export function NoticeStack() {
  const pages = useAtomValue(browserChildVisibleAtom);
  const { notice_corner, notice_corner_browser, toast_accent_border = true } = useAtomValue(configAtom);
  return (
    <Toaster
      position={toasterPosition(pages, notice_corner, notice_corner_browser)}
      accentBorder={toast_accent_border}
    >
      <WorktreeGate />
    </Toaster>
  );
}
