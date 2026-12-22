import { useRef } from "react";
import { ChevronDown, ExternalLink } from "lucide-react";
import { MenuContent, MenuItem, MenuRoot, MenuTrigger } from "@/components/ui/dropdown-menu";
import { focusTerminalIfUnfocused, focusTerminalZone } from "@/lib/focusTerminalZone";
import { cn } from "@/lib/utils";

import zedLogo from "@/assets/editors/zed.svg";
import vscodeLogo from "@/assets/editors/vscode.svg";
import cursorLogo from "@/assets/editors/cursor.svg";
import webstormLogo from "@/assets/editors/webstorm.svg";
import phpstormLogo from "@/assets/editors/phpstorm.svg";
import pycharmLogo from "@/assets/editors/pycharm.svg";
import neovimLogo from "@/assets/editors/neovim.svg";
import vimLogo from "@/assets/editors/vim.svg";
import sublimeLogo from "@/assets/editors/sublime.png";
import windsurfLogo from "@/assets/editors/windsurf.svg";
import antigravityLogo from "@/assets/editors/antigravity.png";

const EDITOR_LOGO_MAP: Record<string, string> = {
  zed: zedLogo,
  code: vscodeLogo,
  cursor: cursorLogo,
  webstorm: webstormLogo,
  phpstorm: phpstormLogo,
  pycharm: pycharmLogo,
  nvim: neovimLogo,
  vim: vimLogo,
  subl: sublimeLogo,
  windsurf: windsurfLogo,
  antigravity: antigravityLogo,
};

export interface EditorInfo {
  id: string;
  name: string;
  command: string;
  available: boolean;
}

export function EditorIcon({ editorId, size = 14 }: { editorId: string; size?: number }) {
  const logo = EDITOR_LOGO_MAP[editorId];
  if (logo) {
    return <img src={logo} alt="" width={size} height={size} className="shrink-0" />;
  }
  return <ExternalLink size={size} className="shrink-0" />;
}

export function OpenInEditorMenu({
  editors,
  preferredId,
  onSelect,
}: {
  editors: EditorInfo[];
  preferredId: string;
  onSelect: (editorId: string) => void;
}) {
  const clickedOutsideRef = useRef(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  return (
    <MenuRoot
      onOpenChange={(open, details) => {
        clickedOutsideRef.current = !open && details.reason === "outside-press";
      }}
      onOpenChangeComplete={(open) => {
        if (open) return;
        if (clickedOutsideRef.current) focusTerminalIfUnfocused(triggerRef.current);
        else focusTerminalZone();
      }}
    >
      <MenuTrigger
        ref={triggerRef}
        className="flex h-6 items-center rounded-r border border-l-0 border-border/40 bg-transparent px-1 text-muted-foreground/40 hover:text-foreground hover:bg-secondary/60 transition-colors"
        aria-label="Choose editor"
      >
        <ChevronDown size={10} />
      </MenuTrigger>
      <MenuContent align="end" className="w-44 rounded" finalFocus={false}>
        {editors.map((editor) => (
          <MenuItem
            key={editor.id}
            onClick={() => onSelect(editor.id)}
            className={cn(
              "px-3 py-1.5",
              editor.id === preferredId
                ? "bg-secondary/50 text-foreground"
                : "text-muted-foreground data-highlighted:bg-secondary/50",
            )}
          >
            <EditorIcon editorId={editor.id} size={14} />
            {editor.name}
          </MenuItem>
        ))}
      </MenuContent>
    </MenuRoot>
  );
}
