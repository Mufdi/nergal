import { useEffect, useRef, useState } from "react";
import { FileText } from "lucide-react";
import { ChipSearchInput } from "@/components/ui/ChipSearchInput";
import { invoke } from "@/lib/tauri";
import { noteName } from "@/stores/obsidian";

/// Subset of the `search` command's SearchHit we consume (src/stores/search.ts).
interface SearchHit {
  path: string;
  title: string | null;
  lineText: string;
}

/// Type-to-search vault-note picker that collects notes as removable chips.
/// Drives the workspace-scoped `search` command (same as the vault finder /
/// @@ picker) — no session needed. Selected notes are stored as absolute paths,
/// matching the format the pin flow uses.
export function VaultNoteChipInput({
  value,
  onChange,
  workspaceId,
  vaultSubdir,
  label,
  inputId,
  placeholder = "Type to search vault notes…",
  listAbove,
}: {
  value: string[];
  onChange: (paths: string[]) => void;
  workspaceId: string | null;
  vaultSubdir: string | null;
  label?: string;
  inputId?: string;
  placeholder?: string;
  listAbove?: boolean;
}) {
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ text: string; hits: SearchHit[] }>({ text: "", hits: [] });
  const seqRef = useRef(0);
  const text = query.trim();

  useEffect(() => {
    // Also on empty text: a request in flight must not answer a cleared field.
    const seq = ++seqRef.current;
    if (!text || !workspaceId) return;
    const t = setTimeout(() => {
      invoke<SearchHit[]>("search", {
        query: { text, scopes: [{ kind: "vault" }], titlesOnly: true, maxResults: 8 },
        activeWorkspaceId: workspaceId,
        vaultSubdir: vaultSubdir ?? null,
      })
        .then((hits) => {
          if (seq === seqRef.current) setFound({ text, hits });
        })
        .catch(() => {});
    }, 200);
    return () => clearTimeout(t);
  }, [text, workspaceId, vaultSubdir]);

  const results =
    text && found.text === text
      ? found.hits
          .filter((h) => !value.includes(h.path))
          .map((h) => ({ key: h.path, label: h.title ?? noteName(h.path) }))
      : [];

  return (
    <ChipSearchInput
      chips={value.map((path) => ({ key: path, label: noteName(path) }))}
      chipIcon={<FileText className="size-3 shrink-0 text-muted-foreground" />}
      onRemove={(path) => onChange(value.filter((p) => p !== path))}
      query={query}
      onQueryChange={(next) => {
        // The same text typed again searches again instead of showing the old answer.
        setFound({ text: "", hits: [] });
        setQuery(next);
      }}
      results={results}
      onPick={(path) => {
        if (!value.includes(path)) onChange([...value, path]);
      }}
      label={label}
      inputId={inputId}
      placeholder={placeholder}
      listAbove={listAbove}
    />
  );
}
