import {
  editRecord,
  endSave,
  isDirty,
  isPending,
  judgeDisk,
  keepMineWrite,
  loadText,
  nextWrite,
  startSave,
  type SaveOutcome,
  type SaveWrite,
  type TextRecord,
} from "./fileAutosaveRules";

export interface SavedTextOptions {
  /// `null`: there is no file.
  read: () => Promise<string | null>;
  write: (write: SaveWrite) => Promise<SaveOutcome>;
  delayMs: number;
  onChange: () => void;
  /// The file is gone and there is no unsaved text, or it was gone at the first read.
  onMissing: () => Promise<void>;
}

/// The one owner of a text that is saved to a file: an editor only shows it.
export function createSavedText({ read, write, delayMs, onChange, onMissing }: SavedTextOptions) {
  let record: TextRecord | null = null;
  let loadError: string | null = null;
  /// Bumped by every read and save, so that only the newest read applies.
  let revision = 0;
  /// Revision of the read in flight, 0 when none is.
  let reading = 0;
  let rereadWanted = false;
  let opening: Promise<void> | null = null;
  let running: Promise<void> | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let dropped = false;

  function commit(next: TextRecord): void {
    record = next;
    onChange();
  }

  function clearTimer(): void {
    if (timer === null) return;
    clearTimeout(timer);
    timer = null;
  }

  function schedule(): void {
    clearTimer();
    timer = setTimeout(() => {
      timer = null;
      startWrite();
    }, delayMs);
  }

  async function judge(disk: string | null): Promise<void> {
    if (!record) return;
    const next = judgeDisk(record, disk);
    if (next === null) return onMissing();
    if (next !== record) commit(next);
    // A running timer is not restarted: each own save produces a report.
    if (record && timer === null && !running && nextWrite(record)) schedule();
  }

  function open(): Promise<void> {
    if (dropped || record) return Promise.resolve();
    if (opening) return opening;
    if (loadError !== null) {
      loadError = null;
      onChange();
    }
    const fail = (message: string) => {
      loadError = message;
      onChange();
    };
    opening = read()
      .then(
        async (raw) => {
          opening = null;
          if (dropped) return;
          if (raw === null) {
            fail("the file no longer exists");
            return onMissing();
          }
          commit(loadText(raw));
          if (!rereadWanted) return;
          rereadWanted = false;
          await diskChanged();
        },
        (err: unknown) => {
          opening = null;
          if (!dropped) fail(String(err));
        },
      );
    return opening;
  }

  function diskChanged(): Promise<void> {
    if (dropped) return Promise.resolve();
    if (!record) {
      if (!opening) return open();
      rereadWanted = true;
      return opening;
    }
    if (running) {
      rereadWanted = true;
      return running;
    }
    const started = ++revision;
    reading = started;
    return read().then(
      async (disk) => {
        if (dropped || started !== revision) return;
        reading = 0;
        await judge(disk);
      },
      (err: unknown) => {
        if (started === revision) reading = 0;
        console.warn("[savedText] read failed:", err);
      },
    );
  }

  function startWrite(request: SaveWrite | null = record && nextWrite(record)): void {
    if (dropped || !record) return;
    if (!request || running) return;
    clearTimer();
    if (reading !== 0) rereadWanted = true;
    reading = 0;
    revision += 1;
    const ended = (outcome: SaveOutcome) => {
      running = null;
      if (dropped || !record) return;
      if (outcome.status === "changed" || outcome.status === "missing") {
        const disk = outcome.status === "changed" ? outcome.disk : null;
        record = { ...record, saving: false, error: null };
        void judge(disk);
        onChange();
      } else {
        commit(endSave(record, request, outcome));
        // A failed save waits for the next change; a pending timer means the user is still typing.
        if (record.error === null && timer === null) startWrite();
      }
      if (rereadWanted && !running) {
        rereadWanted = false;
        void diskChanged();
      }
    };
    record = startSave(record);
    running = write(request).then(ended, (err: unknown) => ended({ status: "failed", error: String(err) }));
    onChange();
  }

  function loadDisk(): void {
    if (!record || record.saving || !record.conflict) return;
    const atClick = record.text;
    const attempt = () => {
      const started = ++revision;
      reading = 0;
      const wanted = () => !dropped && record !== null && !record.saving && record.conflict !== null;
      read().then(
        (disk) => {
          if (!wanted()) return;
          if (started !== revision) return attempt();
          // Text typed after the click was not given up.
          if (record!.text !== atClick || disk === null) return void judge(disk);
          clearTimer();
          commit(loadText(disk));
        },
        (err: unknown) => {
          if (wanted() && started === revision) commit({ ...record!, loadDiskError: String(err) });
        },
      );
    };
    attempt();
  }

  return {
    get record() {
      return record;
    },
    get loadError() {
      return loadError;
    },
    open,
    diskChanged,
    loadDisk,
    keepMine: () => startWrite(record && keepMineWrite(record)),
    edit(text: string): void {
      if (dropped || !record || text === record.text) return;
      schedule();
      let next = editRecord(record, text);
      if (next.conflict?.kind === "changed") {
        const judged = judgeDisk(next, next.conflict.disk);
        if (judged && !judged.conflict && !isDirty(judged)) next = judged;
      }
      commit(next);
    },
    /// Writes until nothing is left or nothing more can be written. True once nothing is pending.
    async save(): Promise<boolean> {
      for (;;) {
        if (dropped || !record) return true;
        startWrite();
        if (!running) return !isPending(record);
        await running;
        if (record.error !== null) return false;
      }
    },
    drop(): void {
      dropped = true;
      clearTimer();
    },
  };
}

export type SavedText = ReturnType<typeof createSavedText>;
