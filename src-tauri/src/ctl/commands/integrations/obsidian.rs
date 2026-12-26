use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::vault::{self, Kind};
use crate::commands::{injection_tier_core, pre_bootstrap_core, resolve_note_in_vault};
use crate::ctl::CtlError;
use crate::ctl::commands::common::detail;
use crate::ctl::commands::git_files::emit_domain;
use crate::ctl::commands::git_files::util::{
    Out, arg_str, cut_output, db_effect, db_read, effect, json_of, need, read, read_ctl,
};
use crate::ctl::commands::resolve::session_id_of;
use crate::ctl::confine::{ConfinementDirs, Mode};
use crate::ctl::precheck::PrecheckOutcome;
use crate::mcp::{CallerInfo, DaemonContext};
use crate::obsidian::config::{
    ObsidianConfig, normalize_file_channels, override_fields, resolve_with,
};

const CONFIG_FIELDS: [&str; 10] = [
    "vault_root",
    "vault_name",
    "session_log_path",
    "quick_capture_path",
    "moc_path",
    "templates_path",
    "backlinks_enabled",
    "render_wikilinks",
    "search_subdir",
    "default_pinned_note_paths",
];

const DIALOG_FIELDS: [&str; 6] = [
    "vault_root",
    "session_log_path",
    "quick_capture_path",
    "moc_path",
    "templates_path",
    "search_subdir",
];

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Option<Out> {
    Some(match name {
        "obsidian.config-get" => config_get(ctx, args).await,
        "obsidian.uri" => uri(ctx, args).await,
        "obsidian.pre-bootstrap" => pre_bootstrap(ctx, args).await,
        "obsidian.templates" => templates(ctx, args).await,
        "obsidian.pins" => pins(ctx, caller, args).await,
        "obsidian.read-note" => read_note(ctx, caller, args).await,
        "obsidian.resolve-note" => resolve_note(ctx, args).await,
        "obsidian.injection-tier" => injection_tier(ctx, caller, args).await,
        "obsidian.config-set" => config_set(ctx, args).await,
        "obsidian.create-project-note" => create_project_note(ctx, args).await,
        "obsidian.quick-capture" => quick_capture(ctx, args).await,
        "obsidian.pin" => pin(ctx, caller, args).await,
        "obsidian.unpin" => unpin(ctx, caller, args).await,
        "obsidian.reinject-note" => reinject_note(ctx, caller, args).await,
        _ => return None,
    })
}

pub(super) async fn precheck(
    name: &str,
    ctx: &DaemonContext,
    args: &Value,
) -> Option<Result<PrecheckOutcome, CtlError>> {
    match name {
        "obsidian.config-set" => Some(precheck_config_set(ctx, args).await),
        _ => None,
    }
}

pub(super) fn no_vault() -> CtlError {
    CtlError::new(
        "no_vault",
        "no Obsidian vault is configured for this workspace",
    )
    .with_hint("set `vault_root` with `obsidian.config-set`")
}

async fn workspace_exists(ctx: &DaemonContext, id: &str) -> Result<(), CtlError> {
    let wanted = id.to_string();
    let known = db_read(ctx, move |db| {
        Ok(db.get_workspaces()?.iter().any(|w| w.id == wanted))
    })
    .await?;
    if known {
        return Ok(());
    }
    Err(
        CtlError::new("unknown_workspace", format!("no workspace with id `{id}`"))
            .with_hint("run `workspace.list` to see the ids"),
    )
}

async fn stored_config(ctx: &DaemonContext, id: &str) -> Result<ObsidianConfig, CtlError> {
    let wanted = id.to_string();
    let stored = db_read(ctx, move |db| db.get_obsidian_config(&wanted)).await?;
    Ok(stored.unwrap_or_else(ObsidianConfig::defaults))
}

async fn resolved_config(ctx: &DaemonContext, id: &str) -> Result<ObsidianConfig, CtlError> {
    let wanted = id.to_string();
    let overrides = ctx.ctl.ports.paths.obsidian_override();
    db_read(ctx, move |db| {
        resolve_with(&wanted, |ws| db.get_obsidian_config(ws), &overrides)
    })
    .await
}

fn root_of(config: &ObsidianConfig) -> Option<PathBuf> {
    config
        .vault_root
        .as_deref()
        .filter(|root| !root.trim().is_empty())
        .map(PathBuf::from)
}

pub(super) struct Scope {
    pub(super) workspace_id: String,
    session_id: Option<String>,
    config: ObsidianConfig,
}

impl Scope {
    pub(super) fn root(&self) -> Result<PathBuf, CtlError> {
        root_of(&self.config).ok_or_else(no_vault)
    }
}

pub(super) async fn workspace_scope(ctx: &DaemonContext, args: &Value) -> Result<Scope, CtlError> {
    let id = need(args, "workspace_id")?.to_string();
    workspace_exists(ctx, &id).await?;
    let config = resolved_config(ctx, &id).await?;
    Ok(Scope {
        workspace_id: id,
        session_id: None,
        config,
    })
}

async fn session_scope(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<Scope, CtlError> {
    let session_id = session_id_of(caller, args)?;
    let row = crate::ctl::commands::git_files::util::session_row_pooled(ctx, &session_id).await?;
    let config = resolved_config(ctx, &row.workspace_id).await?;
    Ok(Scope {
        workspace_id: row.workspace_id,
        session_id: Some(session_id),
        config,
    })
}

async fn either_scope(
    ctx: &DaemonContext,
    caller: &CallerInfo,
    args: &Value,
) -> Result<Scope, CtlError> {
    if args.get("workspace_id").is_some() {
        workspace_scope(ctx, args).await
    } else {
        session_scope(ctx, caller, args).await
    }
}

async fn vault_path(
    ctx: &DaemonContext,
    root: &Path,
    path: &str,
    mode: Mode,
    kind: Kind,
) -> Result<PathBuf, CtlError> {
    let (dirs, root, path) = (
        ctx.ctl.confinement.clone(),
        root.to_path_buf(),
        path.to_string(),
    );
    read_ctl(ctx, None, move || {
        vault::resolve(&dirs, &root, &path, mode, kind)
    })
    .await
}

async fn config_get(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    let mut out = json_of(&scope.config)?;
    out["workspace_id"] = json!(scope.workspace_id);
    out["enabled"] = json!(root_of(&scope.config).is_some());
    Ok(out)
}

async fn uri(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    scope.root()?;
    let path = PathBuf::from(need(args, "path")?);
    let (config, heading, block) = (
        scope.config,
        arg_str(args, "heading").map(str::to_string),
        arg_str(args, "block").map(str::to_string),
    );
    let built = crate::obsidian::paths::to_obsidian_uri(
        &config,
        &path,
        heading.as_deref(),
        block.as_deref(),
    )
    .ok_or_else(|| CtlError::new("path_denied", "the path is outside the configured vault"))?;
    Ok(json!({"uri": built}))
}

async fn pre_bootstrap(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "workspace_id")?.to_string();
    workspace_exists(ctx, &id).await?;
    let overrides = ctx.ctl.ports.paths.obsidian_override();
    let found = db_read(ctx, move |db| {
        pre_bootstrap_core(db, &id, &overrides, &db.get_workspaces()?)
            .map_err(|message| anyhow::anyhow!(message))
    })
    .await?;
    Ok(json!({"pre_bootstrap": json_of(&found)?}))
}

async fn templates(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    let dir = match scope
        .config
        .templates_path
        .as_deref()
        .filter(|dir| !dir.is_empty())
    {
        Some(dir) => {
            let root = scope.root()?;
            Some(vault_path(ctx, &root, dir, Mode::Read, Kind::Folder).await?)
        }
        None => None,
    };
    let app = ctx.ctl.ports.app.clone();
    let (watched, workspace) = (dir.clone(), scope.workspace_id.clone());
    effect(None, move || {
        if app.templates_workspace().as_deref() == Some(workspace.as_str()) {
            app.rewatch_templates(watched)
        } else {
            Ok(())
        }
    })
    .await?;
    let mut config = scope.config;
    config.templates_path = dir.map(|dir| dir.to_string_lossy().into_owned());
    let listed = read(ctx, None, move || {
        crate::obsidian::templates::list_templates(&config).map_err(|e| format!("{e:#}"))
    })
    .await?;
    Ok(json!({"templates": json_of(&listed)?}))
}

async fn pins(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    if let Some(workspace) = arg_str(args, "workspace_id") {
        workspace_exists(ctx, workspace).await?;
        let mut all = db_read(ctx, |db| db.all_workspace_default_pins()).await?;
        return Ok(json!({
            "workspace_id": workspace,
            "pins": all.remove(workspace).unwrap_or_default(),
        }));
    }
    let session = session_id_of(caller, args)?;
    crate::ctl::commands::git_files::util::session_row_pooled(ctx, &session).await?;
    let wanted = session.clone();
    let pinned = db_read(ctx, move |db| db.get_pinned_notes(&wanted)).await?;
    Ok(json!({"session_id": session, "pins": pinned}))
}

async fn read_note(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let scope = either_scope(ctx, caller, args).await?;
    let root = scope.root()?;
    let resolved = vault_path(ctx, &root, need(args, "path")?, Mode::Read, Kind::Note).await?;
    let shown = resolved.clone();
    let text = read(ctx, None, move || {
        std::fs::read_to_string(&shown).map_err(|e| format!("reading the note failed: {e}"))
    })
    .await?;
    let (content, truncated) = cut_output(&text);
    Ok(json!({
        "path": resolved.to_string_lossy(),
        "content": content,
        "truncated": truncated,
    }))
}

async fn resolve_note(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    let root = scope.root()?;
    let name = need(args, "name")?.to_string();
    let (dirs, checked) = (ctx.ctl.confinement.clone(), root.clone());
    let found = read_ctl(ctx, None, move || {
        let canonical = vault::check_root(&dirs, &checked)?;
        let hit = resolve_note_in_vault(&canonical, &name);
        Ok(hit
            .filter(|path| vault::resolve(&dirs, &canonical, path, Mode::Read, Kind::Note).is_ok()))
    })
    .await?;
    Ok(json!({"path": found}))
}

async fn injection_tier(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let session = session_id_of(caller, args)?;
    crate::ctl::commands::git_files::util::session_row_pooled(ctx, &session).await?;
    let (agents, shared) = (ctx.agents.clone(), ctx.db.clone());
    let wanted = session.clone();
    let tier = read(ctx, None, move || {
        Ok(injection_tier_core(&agents, &shared, &wanted))
    })
    .await?;
    Ok(json!({"session_id": session, "tier": tier}))
}

fn path_error(field: &str, error: CtlError) -> CtlError {
    CtlError::new("path_denied", format!("`{field}`: {}", error.message))
}

fn string_field(
    patch: &Map<String, Value>,
    field: &str,
) -> Result<Option<Option<String>>, CtlError> {
    match patch.get(field) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            Ok(Some((!trimmed.is_empty()).then(|| trimmed.to_string())))
        }
        Some(_) => Err(CtlError::new(
            "invalid_args",
            format!("`{field}` must be text or null"),
        )),
    }
}

fn bool_field(patch: &Map<String, Value>, field: &str) -> Result<Option<bool>, CtlError> {
    match patch.get(field) {
        None => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(CtlError::new(
            "invalid_args",
            format!("`{field}` must be true or false"),
        )),
    }
}

struct Merged {
    config: ObsidianConfig,
    touched: Vec<&'static str>,
    raw_search_subdir: Option<String>,
}

fn patch_of(args: &Value) -> Result<&Map<String, Value>, CtlError> {
    let patch = args
        .get("config")
        .and_then(Value::as_object)
        .ok_or_else(|| CtlError::new("invalid_args", "`config` must be an object"))?;
    if let Some(unknown) = patch
        .keys()
        .find(|key| !CONFIG_FIELDS.contains(&key.as_str()))
    {
        return Err(CtlError::new(
            "invalid_args",
            format!("`{unknown}` is not an Obsidian setting"),
        )
        .with_hint(format!("the settings are {}", CONFIG_FIELDS.join(", "))));
    }
    Ok(patch)
}

fn merge(stored: ObsidianConfig, patch: &Map<String, Value>) -> Result<Merged, CtlError> {
    let mut config = stored;
    let mut touched: Vec<&'static str> = Vec::new();
    let mut probe = ObsidianConfig::defaults();
    let mut raw_search_subdir = None;
    macro_rules! text {
        ($field:ident) => {
            if let Some(value) = string_field(patch, stringify!($field))? {
                probe.$field = value.clone();
                config.$field = value;
                touched.push(stringify!($field));
            }
        };
    }
    text!(vault_root);
    text!(session_log_path);
    text!(quick_capture_path);
    text!(moc_path);
    text!(templates_path);
    if let Some(value) = string_field(patch, "search_subdir")? {
        raw_search_subdir = value.clone();
        probe.search_subdir = value.clone();
        config.search_subdir = value;
        touched.push("search_subdir");
    }
    normalize_file_channels(&mut probe);
    for field in &touched {
        match *field {
            "vault_root" => config.vault_root = probe.vault_root.clone(),
            "session_log_path" => config.session_log_path = probe.session_log_path.clone(),
            "quick_capture_path" => config.quick_capture_path = probe.quick_capture_path.clone(),
            "moc_path" => config.moc_path = probe.moc_path.clone(),
            "templates_path" => config.templates_path = probe.templates_path.clone(),
            "search_subdir" => config.search_subdir = probe.search_subdir.clone(),
            _ => {}
        }
    }
    if let Some(value) = string_field(patch, "vault_name")? {
        config.vault_name = value;
        touched.push("vault_name");
    }
    if let Some(value) = bool_field(patch, "backlinks_enabled")? {
        config.backlinks_enabled = value;
        touched.push("backlinks_enabled");
    }
    if let Some(value) = bool_field(patch, "render_wikilinks")? {
        config.render_wikilinks = value;
        touched.push("render_wikilinks");
    }
    if let Some(value) = patch.get("default_pinned_note_paths") {
        let list = value
            .as_array()
            .ok_or_else(|| {
                CtlError::new("invalid_args", "`default_pinned_note_paths` must be a list")
            })?
            .iter()
            .map(|item| {
                item.as_str().map(str::to_string).ok_or_else(|| {
                    CtlError::new(
                        "invalid_args",
                        "`default_pinned_note_paths` must hold note paths",
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        config.default_pinned_note_paths = list;
        touched.push("default_pinned_note_paths");
    }
    Ok(Merged {
        config,
        touched,
        raw_search_subdir,
    })
}

const PATH_FIELDS: [&str; 6] = [
    "session_log_path",
    "quick_capture_path",
    "moc_path",
    "templates_path",
    "search_subdir",
    "default_pinned_note_paths",
];

fn carries_a_path(config: &ObsidianConfig, field: &str) -> bool {
    let set = |value: &Option<String>| value.as_deref().is_some_and(|text| !text.is_empty());
    match field {
        "session_log_path" => set(&config.session_log_path),
        "quick_capture_path" => set(&config.quick_capture_path),
        "moc_path" => set(&config.moc_path),
        "templates_path" => set(&config.templates_path),
        "search_subdir" => set(&config.search_subdir),
        _ => !config.default_pinned_note_paths.is_empty(),
    }
}

/// The stored form is the canonical path `vault::resolve` returns, so no later reader joins a
/// relative value against its own working directory.
fn settle_absolute(
    dirs: &ConfinementDirs,
    root: &Path,
    field: &str,
    slot: &mut Option<String>,
    mode: Mode,
    kind: Kind,
) -> Result<(), CtlError> {
    let Some(path) = slot.clone() else {
        return Ok(());
    };
    if !Path::new(&path).is_absolute() {
        return Err(path_error(
            field,
            CtlError::new("path_denied", "must be an absolute path inside the vault"),
        ));
    }
    let canonical =
        vault::resolve(dirs, root, &path, mode, kind).map_err(|e| path_error(field, e))?;
    *slot = Some(canonical.to_string_lossy().into_owned());
    Ok(())
}

/// Only fields in the call are checked, plus every stored path when the vault root itself
/// changes: a stored value outside the vault that the call does not touch is left alone. The
/// checked fields come back in their canonical form.
fn validate(dirs: &ConfinementDirs, merged: &mut Merged) -> Result<(), CtlError> {
    let touched = merged.touched.clone();
    let root_changed = touched.contains(&"vault_root");
    let wants = |field: &str| root_changed || touched.contains(&field);
    let Some(root) = root_of(&merged.config) else {
        let carries = touched
            .iter()
            .any(|field| PATH_FIELDS.contains(field) && carries_a_path(&merged.config, field));
        return if carries { Err(no_vault()) } else { Ok(()) };
    };
    if root_changed {
        if !Path::new(&root).is_absolute() {
            return Err(path_error(
                "vault_root",
                CtlError::new("path_denied", "must be an absolute folder"),
            ));
        }
        vault::check_root(dirs, &root).map_err(|e| path_error("vault_root", e))?;
    }
    if !PATH_FIELDS.iter().any(|field| wants(field)) {
        return Ok(());
    }
    let config = &mut merged.config;
    if wants("session_log_path") {
        settle_absolute(
            dirs,
            &root,
            "session_log_path",
            &mut config.session_log_path,
            Mode::Write,
            Kind::Note,
        )?;
    }
    if wants("quick_capture_path") {
        settle_absolute(
            dirs,
            &root,
            "quick_capture_path",
            &mut config.quick_capture_path,
            Mode::Write,
            Kind::Note,
        )?;
    }
    if wants("moc_path") {
        settle_absolute(
            dirs,
            &root,
            "moc_path",
            &mut config.moc_path,
            Mode::Write,
            Kind::Folder,
        )?;
    }
    if wants("templates_path") {
        settle_absolute(
            dirs,
            &root,
            "templates_path",
            &mut config.templates_path,
            Mode::Read,
            Kind::Folder,
        )?;
    }
    if wants("search_subdir") {
        let value = merged
            .raw_search_subdir
            .as_deref()
            .or(config.search_subdir.as_deref());
        if let Some(value) = value {
            vault::check_relative_subdir(value).map_err(|e| path_error("search_subdir", e))?;
        }
    }
    if wants("default_pinned_note_paths") {
        for pin in &mut config.default_pinned_note_paths {
            let resolved = vault::resolve(dirs, &root, pin, Mode::Read, Kind::Note)
                .map_err(|e| path_error("default_pinned_note_paths", e))?;
            *pin = resolved.to_string_lossy().into_owned();
        }
    }
    Ok(())
}

async fn precheck_config_set(
    ctx: &DaemonContext,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let id = need(args, "workspace_id")?.to_string();
    workspace_exists(ctx, &id).await?;
    let patch = patch_of(args)?.clone();
    let stored = stored_config(ctx, &id).await?;
    let (dirs, shown) = (ctx.ctl.confinement.clone(), stored.clone());
    let merged = read_ctl(ctx, None, move || {
        let mut merged = merge(shown, &patch)?;
        validate(&dirs, &mut merged)?;
        Ok(merged)
    })
    .await?;
    let mut details = vec![detail("Workspace", &id)];
    for field in DIALOG_FIELDS {
        let value = match field {
            "vault_root" => merged.config.vault_root.clone(),
            "session_log_path" => merged.config.session_log_path.clone(),
            "quick_capture_path" => merged.config.quick_capture_path.clone(),
            "moc_path" => merged.config.moc_path.clone(),
            "templates_path" => merged.config.templates_path.clone(),
            _ => merged.config.search_subdir.clone(),
        };
        let marker = if merged.touched.contains(&field) {
            ""
        } else {
            " (unchanged)"
        };
        details.push(detail(
            field,
            &format!("{}{marker}", value.as_deref().unwrap_or("(not set)")),
        ));
    }
    details.push(detail(
        "default_pinned_note_paths",
        &merged.config.default_pinned_note_paths.join(", "),
    ));
    Ok(PrecheckOutcome {
        details,
        ..PrecheckOutcome::default()
    })
}

async fn config_set(ctx: &DaemonContext, args: &Value) -> Out {
    let id = need(args, "workspace_id")?.to_string();
    workspace_exists(ctx, &id).await?;
    let patch = patch_of(args)?.clone();
    let overrides_path = ctx.ctl.ports.paths.obsidian_override();
    let dirs = ctx.ctl.confinement.clone();
    let (shared, fresh) = (ctx.db.clone(), id.clone());
    let (saved, touched) = effect(None, move || {
        let guard = shared.lock().map_err(|_| "db lock poisoned".to_string())?;
        let stored = guard
            .get_obsidian_config(&fresh)
            .map_err(|e| format!("{e:#}"))?
            .unwrap_or_else(ObsidianConfig::defaults);
        let mut merged = match merge(stored, &patch) {
            Ok(merged) => merged,
            Err(refusal) => return Ok(Err(refusal)),
        };
        if let Err(refusal) = validate(&dirs, &mut merged) {
            return Ok(Err(refusal));
        }
        guard
            .upsert_obsidian_config(&fresh, &merged.config)
            .map_err(|e| format!("{e:#}"))?;
        Ok(Ok((merged.config, merged.touched)))
    })
    .await??;
    let shadowed: Vec<&str> = override_fields(&overrides_path)
        .into_iter()
        .filter(|field| touched.contains(field))
        .collect();
    let resolved = resolved_config(ctx, &id).await?;
    ctx.ctl.ports.app.emit(
        "obsidian:config-changed",
        json!({"workspace_id": id, "config": resolved}),
    );
    Ok(json!({
        "workspace_id": id,
        "config": json_of(&saved)?,
        "shadowed_by_override": shadowed,
    }))
}

async fn create_project_note(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    let saved = stored_config(ctx, &scope.workspace_id).await?;
    let root = root_of(&saved).ok_or_else(no_vault)?;
    let target = vault_path(
        ctx,
        &root,
        need(args, "target_path")?,
        Mode::Write,
        Kind::Note,
    )
    .await?;
    let wanted = scope.workspace_id.clone();
    let workspace = db_read(ctx, move |db| {
        Ok(db.get_workspaces()?.into_iter().find(|w| w.id == wanted))
    })
    .await?
    .ok_or_else(|| CtlError::new("unknown_workspace", "the workspace no longer exists"))?;
    let outcome = effect(
        None,
        move || match crate::obsidian::bootstrap::create_project_note_at(
            &target,
            &workspace.name,
            &workspace.repo_path,
        ) {
            Ok(outcome) => Ok(Ok(outcome)),
            Err(error) if crate::obsidian::channels::is_symlink_refusal(&error) => {
                Ok(Err(CtlError::new(
                    "path_denied",
                    "a symbolic link appeared in the note path after it was checked",
                )))
            }
            Err(error) => Err(format!("{error:#}")),
        },
    )
    .await??;
    Ok(json!({"path": outcome.path.to_string_lossy(), "created": outcome.created}))
}

async fn quick_capture(ctx: &DaemonContext, args: &Value) -> Out {
    let scope = workspace_scope(ctx, args).await?;
    let root = scope.root()?;
    let text = need(args, "text")?.to_string();
    let configured = scope
        .config
        .quick_capture_path
        .clone()
        .filter(|path| !path.is_empty())
        .ok_or_else(|| {
            CtlError::new(
                "not_configured",
                "no quick capture note is configured for this workspace",
            )
            .with_hint("set `quick_capture_path` with `obsidian.config-set`")
        })?;
    let target = vault_path(ctx, &root, &configured, Mode::Write, Kind::Note).await?;
    let wanted = scope.workspace_id.clone();
    let repo = db_read(ctx, move |db| db.workspace_repo_path(&wanted)).await?;
    let mut config = scope.config;
    config.quick_capture_path = Some(target.to_string_lossy().into_owned());
    let repo = repo.map(|path| path.to_string_lossy().into_owned());
    let written =
        effect(
            None,
            move || match crate::obsidian::channels::QuickCaptureWriter::append_vetted(
                &config,
                &text,
                None,
                repo.as_deref(),
            ) {
                Ok(path) => Ok(Ok(path)),
                Err(error) if crate::obsidian::channels::is_symlink_refusal(&error) => {
                    Ok(Err(CtlError::new(
                        "path_denied",
                        "a symbolic link appeared in the quick capture path after it was checked",
                    )))
                }
                Err(error) => Err(format!("{error:#}")),
            },
        )
        .await??
        .ok_or_else(|| CtlError::new("not_configured", "no quick capture note is configured"))?;
    let shown = written.to_string_lossy().into_owned();
    ctx.ctl
        .ports
        .app
        .emit("obsidian:capture-saved", json!(shown));
    Ok(json!({"path": shown}))
}

fn announce_pins(ctx: &DaemonContext, session: &str) {
    ctx.ctl.ports.app.rebuild_pin_watcher();
    emit_domain(&*ctx.ctl.host, "vault-pins", Some(session), None, None);
}

async fn pin(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let scope = session_scope(ctx, caller, args).await?;
    let session = scope.session_id.clone().unwrap_or_default();
    let root = scope.root()?;
    let resolved = vault_path(ctx, &root, need(args, "path")?, Mode::Read, Kind::Note).await?;
    let stored = resolved.to_string_lossy().into_owned();
    let wanted = session.clone();
    let pinned = db_effect(ctx, move |db| {
        db.add_pinned_note(&wanted, &stored)?;
        db.get_pinned_notes(&wanted)
    })
    .await?;
    announce_pins(ctx, &session);
    Ok(json!({"session_id": session, "pins": pinned}))
}

async fn unpin(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let scope = session_scope(ctx, caller, args).await?;
    let session = scope.session_id.clone().unwrap_or_default();
    let root = scope.root()?;
    let given = need(args, "path")?.to_string();
    let resolved = vault_path(ctx, &root, &given, Mode::Read, Kind::Note).await?;
    let named = resolved.to_string_lossy().into_owned();
    let wanted = session.clone();
    let pinned = db_effect(ctx, move |db| {
        db.remove_pinned_note(&wanted, &named)?;
        db.remove_pinned_note(&wanted, &given)?;
        db.get_pinned_notes(&wanted)
    })
    .await?;
    announce_pins(ctx, &session);
    Ok(json!({"session_id": session, "pins": pinned}))
}

/// The same readiness rules as `session.send`: a paste into another session's input box would
/// mix into the draft its user is typing.
pub(super) fn refuse_unless_ready_for_a_paste(
    ctx: &DaemonContext,
    session: &str,
) -> Result<(), CtlError> {
    use crate::ctl::commands::session_ops::not_ready;
    use crate::mcp::delivery::NotReady;
    let delivery = &*ctx.delivery;
    if let Some(reason) = delivery.not_ready_reason(session) {
        return Err(not_ready(reason));
    }
    if delivery.ready_for_wake(session).is_none() {
        return Err(not_ready(NotReady::WrongGroup));
    }
    if !delivery.draft_clean(session) {
        return Err(not_ready(NotReady::DraftDirty));
    }
    Ok(())
}

async fn reinject_note(ctx: &DaemonContext, caller: &CallerInfo, args: &Value) -> Out {
    let scope = session_scope(ctx, caller, args).await?;
    let session = scope.session_id.clone().unwrap_or_default();
    let root = scope.root()?;
    let resolved = vault_path(ctx, &root, need(args, "path")?, Mode::Read, Kind::Note).await?;
    if caller.session.as_deref() != Some(session.as_str()) {
        refuse_unless_ready_for_a_paste(ctx, &session)?;
    }
    let pty = ctx.ctl.ports.pty.clone();
    let (target, wanted) = (resolved.clone(), session.clone());
    effect(None, move || {
        let body = std::fs::read_to_string(&target)
            .map_err(|e| format!("reading the note failed: {e}"))?;
        let block = crate::pty::reinject_note_block(&target, &body);
        pty.paste(&wanted, &block, false)
    })
    .await?;
    Ok(json!({"session_id": session, "path": resolved.to_string_lossy(), "submitted": false}))
}
