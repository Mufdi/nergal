import type { RefObject } from "react";
import { useAtomValue } from "jotai";
import { MessageSquare, Trash2, X } from "lucide-react";
import { Kbd } from "@/components/ui/kbd";
import { prDraftMapAtom, type PrAnnotation } from "@/stores/git";

export function PrSavedNote({ annotation, onDelete }: { annotation: PrAnnotation; onDelete: (id: string) => void }) {
  return (
    <div className="flex items-start gap-2 border-l-2 border-amber-500/60 bg-amber-500/5 px-3 py-1.5">
      <MessageSquare size={11} className="mt-0.5 shrink-0 text-amber-400" />
      <span className="flex-1 whitespace-pre-wrap text-[11px] text-foreground/90 font-sans">
        {annotation.text}
      </span>
      <button
        onClick={() => onDelete(annotation.id)}
        className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-red-400"
        aria-label="Delete annotation"
      >
        <Trash2 size={10} />
      </button>
    </div>
  );
}

interface PrDraftNoteProps {
  prKey: string;
  inputRef: RefObject<HTMLTextAreaElement | null>;
  onChange: (text: string) => void;
  onSave: () => void;
  onCancel: () => void;
}

export function PrDraftNote({ prKey, inputRef, onChange, onSave, onCancel }: PrDraftNoteProps) {
  // Read here, so that the note slot of the list stays the same while the user types.
  const text = useAtomValue(prDraftMapAtom)[prKey]?.text ?? "";
  return (
    <div data-pr-draft className="flex flex-col gap-1 border-l-2 border-amber-500/60 bg-amber-500/5 px-3 py-2">
      <textarea
        ref={inputRef}
        value={text}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.code === "Escape") {
            e.preventDefault();
            onCancel();
          } else if ((e.code === "Enter" || e.code === "NumpadEnter") && (e.ctrlKey || e.metaKey)) {
            e.preventDefault();
            onSave();
          }
        }}
        placeholder="What should change in this chunk? (e.g. use Set instead of Array)"
        rows={3}
        className="w-full resize-none rounded bg-card border border-border/50 px-2 py-1 text-[11px] text-foreground/90 outline-none focus:border-amber-500/50 font-sans"
      />
      <div className="flex items-center gap-2 text-[10px] text-muted-foreground">
        <button
          onClick={onSave}
          className="flex h-6 items-center gap-1 rounded bg-amber-500/20 px-2 text-amber-300 hover:bg-amber-500/30"
        >
          Save <Kbd keys="ctrl+enter" />
        </button>
        <button
          onClick={onCancel}
          className="flex h-6 items-center gap-1 rounded text-muted-foreground hover:bg-secondary"
        >
          <X size={10} /> Esc
        </button>
        <span className="ml-auto">Empty + save = delete</span>
      </div>
    </div>
  );
}
