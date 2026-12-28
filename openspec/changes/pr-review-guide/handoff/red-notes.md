# Red notes: frontend of pr-review-guide

Files: `src/components/git/prGuideView{,Keys,Runs}.test.tsx`, harness `src/test/prGuideWorld.tsx`, fake Tauri boundary `src/test/prGuideTauri.ts`. No production stubs.

## Tauri boundary

- `generate_pr_guide` args: `{ requestId, workspaceId, prNumber }`. `cancel_pr_guide` args: `{ requestId }`, the same id.
- Result: `{ head, diff, sections: [{ title, explanation, chunks: number[] }], partly_read: number[], not_read: number[] }`. Chunk numbers are those of D3. The frontend drops unknown, repeated and not-read numbers; non-numbers never reach it.
- Rejection: `{ code, message? }` with the codes of the plan. A cancelled run rejects with `cancelled`.
- The list row carries `head_ref_oid`.

## View contract

- View strip: buttons `Diff` and `Guide` with `aria-pressed`.
- Section: an element with role `region` and `aria-label` equal to the title, in guide order, `Other changes` included. Its title is a button whose accessible name starts with the title; only the open one has `aria-expanded="true"`. The header of a closed section shows its file names and `+n` / `-n`.
- No other `region` in the Guide view.
- Chunk: role `group`, `aria-label="Chunk n"` (n = number in the diff), `aria-current="true"` on the active one only. It holds its lines (the shared row: sign, then content), the button `Open in Diff`, the read mark, and `n lines` when collapsed.
- A file name shows before the lines of its first chunk in the section.
- Buttons: `Write guide` (the name may go on), `Cancel`, `Update guide`, `Open Settings`, `Previous chunks`, `Next chunks`. Running state: role `status`.
- `Open Settings` sets `settingsSectionRequestAtom` to `mcp` and `settingsOpenAtom` to true.
- Hint bar: `j k` hunk, `g` with `guide` or `diff`, `Ctrl+←/→` with `file` or `section`.
- Focus after `Cancel`: inside the viewer's `[data-scrollable]` container.

## Import order

The test files load `@/test/prGuideWorld` before any store. Loading a store first leaves a registry shortcut without `keys` in the test module graph, and every key press then throws in `parseKeys`.

## Only a walk can prove

Scroll to the active chunk, the fit in a narrow panel and in the full view, sticky or clipped notices, `event.code` of `G` under WebKitGTK, focus rings, and the cost of large pages.

## Not covered here

"Cancel stops the run" and the other backend scenarios belong to groups 2 and 3; only the words the view shows per code are tested here.

# Red notes: backend of pr-review-guide

Files: `src-tauri/src/commands/pr_guide_tests.rs` and `src-tauri/src/commands/ship_pr_list_tests.rs`. Nothing was compiled or run.

## Wiring the builder adds (production files)

- `commands/pr_guide.rs`, declared in `commands/mod.rs`, ends with `#[cfg(all(test, unix))] #[path = "pr_guide_tests.rs"] mod pr_guide_tests;`.
- `commands/ship_pr.rs` adds `#[cfg(all(test, unix))] #[path = "ship_pr_list_tests.rs"] mod ship_pr_list_tests;`.
- `mcp/summary/mod.rs` declares `isolated` at least `pub(crate)`.

## Assumed signatures

In `crate::mcp::summary::isolated`:

```rust
#[async_trait]
pub trait IsolatedEnv: Send + Sync {
    fn config(&self) -> Config;
    fn default_agent_command(&self, cfg: &Config) -> Option<HeadlessPrintCommand>;
    fn api_key(&self) -> anyhow::Result<Option<String>>;
    fn slots(&self) -> &tokio::sync::Semaphore;
    async fn call(&self, cfg: &SummaryConfig, agent_cmd: Option<HeadlessPrintCommand>,
                  instruction: &str, label: &str, content: &str) -> anyhow::Result<String>;
}
```

- `config()` is read again for the check with the slot in hand, so it returns the current config each time. `agent_cmd` is the default command, as translation passes it to `summarize_text`.

In `crate::commands::pr_guide`:

```rust
pub async fn generate_pr_guide_with(db: &SharedDb, gh: &GhBin, env: &dyn IsolatedEnv,
    request_id: &str, workspace_id: &str, pr_number: u32) -> Result<PrGuide, PrGuideError>;
#[tauri::command]
pub async fn cancel_pr_guide(request_id: String);
```

- `PrGuide` and `PrGuideError` are only serialized, so their Rust names are free. JSON: `{head, diff, sections:[{title, explanation, chunks}], partly_read, not_read}` and `{code, message}` (`message` always a string, maybe empty).
- The core registers `request_id` itself (`begin`) before its first await, and runs `gh` off the async threads; a synchronous `gh` call would hang the hold tests.
- The reads keep a deadline that the `GhBin` already carries when it is earlier than 60 seconds. The message stays "GitHub did not answer in 60 seconds.".
- `gh` calls start with `pr view <n>` and `pr diff <n>`. Both head reads parse the JSON of `pr view` (`title`, `body`, `headRefOid`): no `--jq` or `-q`. One `pr view` before and one after each `pr diff`.
- Model input: chunk lines are copied as they are (the `@@` line included, no added indent), title and description as plain text, each file name in full up to the 200 byte line, the overflow line holds "more files". A note about a cut or missing chunk is a line with the word "chunk" and its number that is not exactly `[chunk n]`.
- `message` of `failed` keeps the provider text (first 200 characters or less, with the repeated text inside them).
- The `mod` line of the tests may need `#[allow(clippy::type_complexity)]`, as the translation tests have.
- `list_prs_blocking` keeps its signature; `head_ref_oid` is a `String`, empty when `gh` sends none.
