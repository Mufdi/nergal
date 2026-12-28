import { NATIVE_TAB_ATTR } from "@/hooks/tabRoute";
import type { FileConflict } from "@/lib/fileAutosaveRules";

const noticeButton =
  "rounded border border-current/40 px-1.5 py-0.5 hover:bg-current/10 focus:outline-none focus:ring-1 focus:ring-inset focus:ring-current";

const errorNotice =
  "border-b border-destructive/30 bg-destructive/10 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]";

interface SaveNoticesProps {
  subject: "file" | "note";
  conflict: FileConflict | null;
  loadDiskError: string | null;
  error: string | null;
  onKeepMine: () => void;
  onLoadDisk: () => void;
  /// Offered for a deleted file.
  onDiscard?: () => void;
  /// Offered once a close was refused.
  onCloseWithoutSaving?: () => void;
}

export function SaveNotices({
  subject,
  conflict,
  loadDiskError,
  error,
  onKeepMine,
  onLoadDisk,
  onDiscard,
  onCloseWithoutSaving,
}: SaveNoticesProps) {
  const closeButton = onCloseWithoutSaving && (
    <button type="button" className={noticeButton} onClick={onCloseWithoutSaving}>
      Close without saving
    </button>
  );
  return (
    <>
      {conflict && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-2 border-b border-yellow-500/30 bg-yellow-500/10 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]"
        >
          <span>
            {conflict.kind === "changed"
              ? `This ${subject} changed on disk. Autosave is paused.`
              : `This ${subject} was deleted. Autosave is paused.`}
          </span>
          <span {...{ [NATIVE_TAB_ATTR]: "" }} className="flex flex-wrap gap-1">
            <button type="button" className={noticeButton} onClick={onKeepMine}>
              Keep mine
            </button>
            {conflict.kind === "changed" && (
              <button type="button" className={noticeButton} onClick={onLoadDisk}>
                Load disk version
              </button>
            )}
            {conflict.kind === "deleted" && onDiscard && (
              <button type="button" className={noticeButton} onClick={onDiscard}>
                Discard {subject}
              </button>
            )}
            {closeButton}
          </span>
        </div>
      )}
      {loadDiskError && (
        <div role="alert" className={errorNotice}>
          Could not load the disk version: {loadDiskError}
        </div>
      )}
      {error && (
        <div role="alert" className={`${errorNotice} flex flex-wrap items-center justify-between gap-2`}>
          <span>Not saved: {error}</span>
          <span {...{ [NATIVE_TAB_ATTR]: "" }}>{closeButton}</span>
        </div>
      )}
    </>
  );
}
