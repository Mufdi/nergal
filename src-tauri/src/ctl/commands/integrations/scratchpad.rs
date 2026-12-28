use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::commands::SaveOutcome;
use crate::ctl::CtlError;
use crate::ctl::commands::common::{FRONTEND_WAIT, detail, multiline_detail};
use crate::ctl::commands::git_files::emit_domain;
use crate::ctl::commands::git_files::util::{
    Out, arg_str, db_effect, db_read, effect, json_of, need, read, read_ctl,
};
use crate::ctl::confine::ConfinementDirs;
use crate::ctl::precheck::PrecheckOutcome;
use crate::mcp::{CallerInfo, DaemonContext};
use crate::scratchpad::{
    MAX_NOTE_BYTES, create_note, default_scratchpad_dir, list_notes, read_note, restore_from_trash,
    save_note, sha256, soft_delete, tab_id_from_filename,
};

const EDITORS: &str = "scratchpad.editors";

const KNOWN_PANELS: [&str; 6] = [
    "scratchpad",
    "quick-capture",
    "browser-v4",
    "linear-issue-detail",
    "linear-vault-detail",
    "clickup-task-detail",
];

/// The panels have no opacity control; they open at 0.9 or 0.96, so this floor only stops a
/// stored value from making a window unreadable.
const MIN_OPACITY: f64 = 0.3;

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "scratchpad.path" => path(ctx),
        "scratchpad.tabs" => tabs(ctx).await,
        "scratchpad.read" => read_tab(ctx, args).await,
        "scratchpad.create" => create(ctx, caller).await,
        "scratchpad.close" => close(ctx, caller, args).await,
        "scratchpad.restore" => restore(ctx, caller, args).await,
        "scratchpad.geometry" => geometry(ctx, args).await,
        "scratchpad.set-geometry" => set_geometry(ctx, caller, args).await,
        "scratchpad.write" => write(ctx, args).await,
        _ => return None,
    })
}

fn root_of(ctx: &DaemonContext) -> PathBuf {
    ctx.ctl.ports.paths.scratchpad_root()
}

fn hash_text(text: &str) -> String {
    sha256(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn unknown_tab(tab: &str) -> CtlError {
    CtlError::new("unknown_tab", format!("no scratchpad note `{tab}`"))
        .with_hint("run `scratchpad.tabs` to see the ids")
}

fn existing_tab<'a>(root: &Path, tab: &'a str) -> Result<&'a str, CtlError> {
    let named = format!("scratch-{tab}.md");
    if tab_id_from_filename(&named).is_none() || !root.join(named).is_file() {
        return Err(unknown_tab(tab));
    }
    Ok(tab)
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}

fn path(ctx: &DaemonContext) -> Out {
    Ok(json!({
        "path": root_of(ctx).to_string_lossy(),
        "default_path": default_scratchpad_dir().to_string_lossy(),
    }))
}

async fn tabs(ctx: &DaemonContext) -> Out {
    let root = root_of(ctx);
    let listed = read(ctx, None, move || list_notes(&root).map_err(failed)).await?;
    Ok(json!({"tabs": json_of(&listed)?}))
}

async fn read_tab(ctx: &DaemonContext, args: &Value) -> Out {
    let tab = need(args, "tab_id")?.to_string();
    let root = root_of(ctx);
    let content = read_existing(ctx, &root, &tab).await?;
    Ok(json!({"tab_id": tab, "hash": hash_text(&content), "content": content}))
}

async fn read_existing(ctx: &DaemonContext, root: &Path, tab: &str) -> Result<String, CtlError> {
    let (root, tab_id) = (root.to_path_buf(), tab.to_string());
    read_ctl(ctx, None, move || {
        existing_tab(&root, &tab_id)?;
        read_note(&root, &tab_id).map_err(|error| CtlError::new("failed", failed(error)))
    })
    .await
}

fn announce(ctx: &DaemonContext, caller: &CallerInfo) {
    emit_domain(
        &*ctx.ctl.host,
        "scratchpad",
        caller.session.as_deref(),
        None,
        None,
    );
}

async fn create(ctx: &DaemonContext, caller: &CallerInfo) -> Out {
    let root = root_of(ctx);
    let tab = effect(None, move || create_note(&root).map_err(failed)).await?;
    announce(ctx, caller);
    Ok(json!({"tab_id": tab}))
}

async fn close(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let tab = need(args, "tab_id")?.to_string();
    let root = root_of(ctx);
    let (probe_root, probe_id) = (root.clone(), tab.clone());
    read(ctx, None, move || {
        Ok(existing_tab(&probe_root, &probe_id).map(|_| ()))
    })
    .await??;
    refuse_if_open(ctx, &tab).await?;
    let id = tab.clone();
    effect(None, move || {
        if let Err(refusal) = existing_tab(&root, &id) {
            return Ok(Err(refusal));
        }
        soft_delete(&root, &id).map_err(failed)?;
        Ok(Ok(()))
    })
    .await??;
    announce(ctx, caller);
    Ok(json!({"tab_id": tab, "closed": true}))
}

async fn restore(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let tab = need(args, "tab_id")?.to_string();
    let root = root_of(ctx);
    let id = tab.clone();
    let restored = effect(None, move || {
        if tab_id_from_filename(&format!("scratch-{id}.md")).is_none() {
            return Ok(false);
        }
        restore_from_trash(&root, &id).map_err(failed)
    })
    .await?;
    if !restored {
        return Err(unknown_tab(&tab).with_hint("only a note closed earlier can be restored"));
    }
    announce(ctx, caller);
    Ok(json!({"tab_id": tab, "restored": true}))
}

async fn geometry(ctx: &DaemonContext, args: &Value) -> Out {
    let panel = need(args, "panel_id")?.to_string();
    let stored = db_read(ctx, move |db| db.get_panel_geometry(&panel)).await?;
    Ok(match stored {
        Some((geometry_json, opacity)) => {
            json!({"geometry_json": geometry_json, "opacity": opacity})
        }
        None => json!({"geometry_json": null, "opacity": null}),
    })
}

async fn set_geometry(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let panel = need(args, "panel_id")?.to_string();
    if !KNOWN_PANELS.contains(&panel.as_str()) {
        return Err(CtlError::new(
            "invalid_args",
            format!("`{panel}` is not a panel with a saved geometry"),
        )
        .with_hint(format!("the panels are {}", KNOWN_PANELS.join(", "))));
    }
    let geometry_json = need(args, "geometry_json")?.to_string();
    let opacity = args
        .get("opacity")
        .and_then(Value::as_f64)
        .ok_or_else(|| CtlError::new("invalid_args", "`opacity` is required"))?;
    if !(0.0..=1.0).contains(&opacity) {
        return Err(CtlError::new(
            "invalid_args",
            "`opacity` must be between 0 and 1",
        ));
    }
    if serde_json::from_str::<Value>(&geometry_json).is_err() {
        return Err(CtlError::new(
            "invalid_args",
            "`geometry_json` must be a JSON text",
        ));
    }
    let opacity = opacity.max(MIN_OPACITY);
    let id = panel.clone();
    db_effect(ctx, move |db| {
        db.set_panel_geometry(&id, &geometry_json, opacity)
    })
    .await?;
    announce(ctx, caller);
    Ok(json!({"panel_id": panel, "opacity": opacity}))
}

fn is_replace(args: &Value) -> bool {
    arg_str(args, "mode") == Some("replace")
}

fn check_mode(args: &Value) -> Result<(), CtlError> {
    match arg_str(args, "mode") {
        None | Some("append" | "replace") => Ok(()),
        Some(other) => Err(CtlError::new(
            "invalid_args",
            format!("`mode` must be `append` or `replace`, got `{other}`"),
        )),
    }
}

/// An editor that holds the note in memory would autosave its own text over a write from here,
/// so a note the window shows (or has unsaved edits for) is refused; with no window there is no
/// editor to race.
async fn refuse_if_open(ctx: &DaemonContext, tab: &str) -> Result<(), CtlError> {
    let answer = match ctx
        .ctl
        .host
        .frontend_call(EDITORS, json!({}), FRONTEND_WAIT)
        .await
    {
        Ok(answer) => answer,
        Err(error) if error.reason == "frontend_unavailable" => return Ok(()),
        Err(_) => {
            return Err(CtlError::new(
                "note_open",
                "could not confirm that the note is closed in the Nergal window",
            )
            .with_hint("try again in a moment, or leave the note to the user"));
        }
    };
    let listed = |field: &str| {
        answer
            .get(field)
            .and_then(Value::as_array)
            .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(tab)))
    };
    if listed("dirty") {
        return Err(CtlError::new(
            "note_dirty",
            "the note has unsaved edits in the Scratchpad editor",
        )
        .with_hint("leave the note to the user, or write to another note"));
    }
    if listed("mounted") {
        return Err(
            CtlError::new("note_open", "the note is open in the Scratchpad editor")
                .with_hint("write when the editor is showing another note, or create a new note"),
        );
    }
    Ok(())
}

pub(super) async fn precheck_write(
    ctx: &DaemonContext,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    check_mode(args)?;
    if !is_replace(args) {
        return Ok(PrecheckOutcome::default());
    }
    let tab = need(args, "tab_id")?.to_string();
    let content = need(args, "content")?.to_string();
    let root = root_of(ctx);
    let id = tab.clone();
    read(ctx, None, move || Ok(existing_tab(&root, &id).map(|_| ()))).await??;
    refuse_if_open(ctx, &tab).await?;
    Ok(PrecheckOutcome {
        details: vec![
            detail("Note", &tab),
            detail("Mode", "replace the whole note"),
            multiline_detail("New content", &content),
        ],
        ..PrecheckOutcome::default()
    })
}

async fn write(ctx: &DaemonContext, args: &Value) -> Out {
    check_mode(args)?;
    let tab = need(args, "tab_id")?.to_string();
    let content = need(args, "content")?.to_string();
    let append = !is_replace(args);
    let expected = arg_str(args, "expected_hash").map(str::to_string);
    let root = root_of(ctx);
    let id = tab.clone();
    let probe_root = root.clone();
    read(ctx, None, move || {
        Ok(existing_tab(&probe_root, &id).map(|_| ()))
    })
    .await??;
    refuse_if_open(ctx, &tab).await?;
    let written = effect(None, move || {
        let hash = write_checked(
            &root,
            &tab,
            &content,
            append,
            expected.as_deref(),
            save_note,
        )?;
        Ok(hash.map(|hash| (tab, hash)))
    })
    .await??;
    let (tab, hash) = written;
    Ok(json!({
        "tab_id": tab,
        "mode": if append { "append" } else { "replace" },
        "hash": hash.iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
    }))
}

fn note_changed() -> CtlError {
    CtlError::new("tab_changed", "the note changed since it was read")
        .with_hint("read it again with `scratchpad.read` and pass the new `hash`")
}

pub(super) fn write_checked(
    root: &Path,
    tab: &str,
    content: &str,
    append: bool,
    expected_hash: Option<&str>,
    write: impl FnOnce(&Path, &str, &str, Option<&str>) -> anyhow::Result<SaveOutcome>,
) -> Result<Result<[u8; 32], CtlError>, String> {
    let current = read_note(root, tab).map_err(failed)?;
    if expected_hash.is_some_and(|hash| hash != hash_text(&current)) {
        return Ok(Err(note_changed()));
    }
    let size = if append {
        current.len() + content.len()
    } else {
        content.len()
    };
    if u64::try_from(size).unwrap_or(u64::MAX) > MAX_NOTE_BYTES {
        return Ok(Err(CtlError::new(
            "invalid_args",
            "the note would be larger than the 1 MiB the Scratchpad shows",
        )
        .with_hint("write a shorter text or create another note")));
    }
    let text = if append {
        format!("{current}{content}")
    } else {
        content.to_string()
    };
    match write(root, tab, &text, Some(&current)).map_err(failed)? {
        SaveOutcome::Written => Ok(Ok(sha256(text.as_bytes()))),
        SaveOutcome::Changed { .. } | SaveOutcome::Missing => Ok(Err(note_changed())),
    }
}

const AGENT_CONFIG_DIRS: [&str; 3] = [".claude", ".codex", ".agents"];

fn scratchpad_denied(why: &str) -> CtlError {
    CtlError::new("path_denied", format!("scratchpad_path {why}"))
}

/// The folder may not exist yet, so the deepest existing ancestor is canonicalized and the
/// missing tail is appended. A `..` in that tail could step back out of what was checked.
fn canonical_with_missing_tail(path: &Path) -> Result<PathBuf, CtlError> {
    let mut existing = path.to_path_buf();
    let mut tail = Vec::new();
    let mut canonical = loop {
        match dunce::canonicalize(&existing) {
            Ok(found) => break found,
            Err(_) => {
                let (Some(parent), Some(name)) = (existing.parent(), existing.file_name()) else {
                    return Err(scratchpad_denied("must be an absolute folder path"));
                };
                tail.push(name.to_os_string());
                existing = parent.to_path_buf();
            }
        }
    };
    for name in tail.into_iter().rev() {
        if name == ".." {
            return Err(scratchpad_denied(
                "must not climb out through a folder that does not exist",
            ));
        }
        canonical.push(name);
    }
    Ok(canonical)
}

/// The same rule as the vault folder, plus any agent configuration folder: a note written there
/// would be loaded by the agents of every later session.
pub(super) fn check_scratchpad_root(
    dirs: &ConfinementDirs,
    path: &Path,
) -> Result<PathBuf, CtlError> {
    let canonical = canonical_with_missing_tail(path)?;
    // The default folder sits under the protected config root, and an agent must be able to
    // put it back after a change.
    if canonical_with_missing_tail(&dirs.config_dir.join("scratchpad"))
        .ok()
        .as_ref()
        == Some(&canonical)
    {
        return Ok(canonical);
    }
    match super::vault::root_problem(dirs, &canonical) {
        Some(super::vault::RootProblem::ProtectedFolder) => {
            return Err(scratchpad_denied("overlaps a protected folder"));
        }
        Some(super::vault::RootProblem::HiddenInHome) => {
            return Err(scratchpad_denied(
                "inside a hidden entry of the home directory is not allowed",
            ));
        }
        None => {}
    }
    let in_agent_config = canonical.components().any(|part| {
        AGENT_CONFIG_DIRS
            .iter()
            .any(|name| part.as_os_str() == *name)
    });
    if in_agent_config {
        return Err(scratchpad_denied(
            "must not be, or sit under, an agent configuration folder (.claude, .codex, .agents)",
        ));
    }
    Ok(canonical)
}
