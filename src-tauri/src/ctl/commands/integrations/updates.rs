use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use super::ports::{CheckedAsset, HTTP_NOT_FOUND};
use crate::ctl::CtlError;
use crate::ctl::commands::common::{detail, failed};
use crate::ctl::commands::git_files::util::{Out, json_of, need, read};
use crate::ctl::precheck::PrecheckOutcome;
use crate::mcp::{CallerInfo, DaemonContext};
use crate::updater::{self, GithubRelease};

const PROVIDER_FETCH_LIMIT: Duration = Duration::from_secs(30);

pub(super) async fn run(
    name: &str,
    ctx: &DaemonContext,
    _caller: &CallerInfo,
    args: &Value,
    pin: Option<&Value>,
) -> Option<Out> {
    Some(match name {
        "updater.check" => check(ctx).await,
        "updater.release-notes" => release_notes(ctx).await,
        "updater.downloaded" => downloaded(ctx, args).await,
        "updater.download" => download(ctx, args, pin).await,
        "system.health" => health(ctx).await,
        "system.diagnostics" => diagnostics(ctx).await,
        "provider.status" => provider_status(ctx, args).await,
        "app.restart" => restart(ctx),
        _ => return None,
    })
}

#[derive(Serialize)]
struct AssetView<'a> {
    name: &'a str,
    url: &'a str,
    size: u64,
}

#[derive(Serialize)]
struct CheckView<'a> {
    current_version: String,
    latest_version: String,
    has_update: bool,
    release_url: String,
    release_notes: Option<String>,
    assets: Vec<AssetView<'a>>,
}

fn fetch_failed(what: &str, error: String) -> CtlError {
    CtlError::new("failed", format!("{what}: {error}"))
}

async fn check(ctx: &DaemonContext) -> Out {
    let body = ctx
        .ctl
        .ports
        .http
        .get_json(updater::GITHUB_RELEASES_URL)
        .await
        .map_err(|e| fetch_failed("github releases", e))?;
    let release: GithubRelease = serde_json::from_value(body)
        .map_err(|e| fetch_failed("github releases body", e.to_string()))?;
    let assets: Vec<CheckedAsset> = release
        .assets
        .iter()
        .map(|asset| CheckedAsset {
            name: asset.name.clone(),
            url: asset.browser_download_url.clone(),
            size: asset.size,
        })
        .collect();
    let result = updater::build_check_result(release).map_err(failed)?;
    let view = CheckView {
        current_version: result.current_version,
        latest_version: result.latest_version,
        has_update: result.has_update,
        release_url: result.release_url,
        release_notes: result.release_notes,
        assets: assets
            .iter()
            .map(|asset| AssetView {
                name: &asset.name,
                url: &asset.url,
                size: asset.size,
            })
            .collect(),
    };
    let out = json_of(&view)?;
    ctx.ctl.ports.app.remember_assets(assets);
    Ok(out)
}

async fn release_notes(ctx: &DaemonContext) -> Out {
    let version = env!("CARGO_PKG_VERSION");
    match ctx
        .ctl
        .ports
        .http
        .get_json(&updater::release_tag_url(version))
        .await
    {
        Err(error) if error == HTTP_NOT_FOUND => Ok(json!({
            "version": version,
            "found": false,
            "notes": null,
            "release_url": null,
        })),
        Err(error) => Err(fetch_failed("github release lookup", error)),
        Ok(body) => {
            let release: GithubRelease = serde_json::from_value(body)
                .map_err(|e| fetch_failed("github release body", e.to_string()))?;
            Ok(json!({
                "version": version,
                "found": true,
                "notes": release.body,
                "release_url": release.html_url,
            }))
        }
    }
}

fn checked_asset(ctx: &DaemonContext, args: &Value) -> Result<CheckedAsset, CtlError> {
    let name = need(args, "asset")?;
    ctx.ctl
        .ports
        .app
        .checked_assets()
        .into_iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| {
            CtlError::new(
                "unknown_asset",
                format!("`{name}` is not an asset of the last update check"),
            )
            .with_hint("run `updater.check` and pass one of the asset names it lists")
        })
}

fn download_target(
    ctx: &DaemonContext,
    asset: &CheckedAsset,
) -> Result<std::path::PathBuf, CtlError> {
    updater::validate_filename(&asset.name).map_err(|e| CtlError::new("invalid_args", e))?;
    if !updater::is_allowed_download_url(&asset.url) {
        return Err(CtlError::new(
            "invalid_args",
            "refusing to download outside github.com hosts",
        ));
    }
    Ok(ctx.ctl.ports.paths.downloads_dir().join(&asset.name))
}

async fn downloaded(ctx: &DaemonContext, args: &Value) -> Out {
    let asset = checked_asset(ctx, args)?;
    updater::validate_filename(&asset.name).map_err(|e| CtlError::new("invalid_args", e))?;
    let target = ctx.ctl.ports.paths.downloads_dir().join(&asset.name);
    let complete = updater::staged_download_complete(&target, Some(asset.size)).await;
    Ok(json!({
        "asset": asset.name,
        "downloaded": complete,
        "path": complete.then(|| target.to_string_lossy().into_owned()),
    }))
}

fn restart(ctx: &DaemonContext) -> Out {
    ctx.ctl.ports.app.request_restart().map_err(failed)?;
    Ok(json!({"restarting": true}))
}

pub(super) fn precheck_restart(ctx: &DaemonContext) -> PrecheckOutcome {
    PrecheckOutcome {
        details: vec![
            detail(
                "Live sessions",
                &ctx.agents.live_session_ids().len().to_string(),
            ),
            detail(
                "Effect",
                "every live session terminal ends and the agents in it stop",
            ),
        ],
        ..PrecheckOutcome::default()
    }
}

pub(super) fn precheck_download(
    ctx: &DaemonContext,
    args: &Value,
) -> Result<PrecheckOutcome, CtlError> {
    let asset = checked_asset(ctx, args)?;
    let target = download_target(ctx, &asset)?;
    let host = url::Url::parse(&asset.url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_string))
        .unwrap_or_default();
    Ok(PrecheckOutcome {
        details: vec![
            detail("Asset", &asset.name),
            detail("Size", &format!("{} bytes", asset.size)),
            detail("From", &host),
            detail("Saved to", &target.to_string_lossy()),
        ],
        pin: Some(pin_of(&asset)),
        ..PrecheckOutcome::default()
    })
}

fn pin_of(asset: &CheckedAsset) -> Value {
    json!({"name": asset.name, "url": asset.url, "size": asset.size})
}

async fn download(ctx: &DaemonContext, args: &Value, pin: Option<&Value>) -> Out {
    let asset = checked_asset(ctx, args)?;
    let pin =
        pin.ok_or_else(|| CtlError::new("internal", "download ran without a pinned asset"))?;
    if *pin != pin_of(&asset) {
        return Err(CtlError::new(
            "target_changed",
            "the asset list changed after the dialog; nothing was downloaded",
        )
        .with_hint("run `updater.check` and retry"));
    }
    let target = download_target(ctx, &asset)?;
    if updater::staged_download_complete(&target, Some(asset.size)).await {
        return Ok(json!({
            "asset": asset.name,
            "path": target.to_string_lossy(),
            "size": asset.size,
            "already_downloaded": true,
        }));
    }
    let size = ctx
        .ctl
        .ports
        .http
        .download(&asset.url, &target)
        .await
        .map_err(|e| fetch_failed("download", e))?;
    Ok(json!({
        "asset": asset.name,
        "path": target.to_string_lossy(),
        "size": size,
        "already_downloaded": false,
    }))
}

async fn health(ctx: &DaemonContext) -> Out {
    let health = read(ctx, None, || Ok(updater::check_system_health())).await?;
    Ok(json!({"missing_binaries": health.missing_binaries}))
}

async fn diagnostics(ctx: &DaemonContext) -> Out {
    let log = ctx.ctl.ports.paths.log_file();
    let home = ctx.ctl.confinement.home.clone();
    let text = read(ctx, None, move || {
        let tail = updater::read_log_tail(&log, updater::DIAGNOSTICS_LOG_LINES);
        Ok(crate::ctl::redact::mask_text(
            &updater::diagnostics_text(&tail),
            &home,
        ))
    })
    .await?;
    Ok(json!({"text": text}))
}

async fn provider_status(ctx: &DaemonContext, args: &Value) -> Out {
    let provider = need(args, "provider")?;
    let endpoint = crate::feeds::provider_summary_endpoint(provider).ok_or_else(|| {
        CtlError::new(
            "unknown_provider",
            format!("no status page for `{provider}`"),
        )
        .with_hint("use claude or openai")
    })?;
    let body = tokio::time::timeout(PROVIDER_FETCH_LIMIT, ctx.ctl.ports.http.get_json(endpoint))
        .await
        .map_err(|_| CtlError::new("command_timeout", "the status page did not answer in time"))?
        .map_err(|e| fetch_failed("provider status", e))?;
    let detail =
        crate::feeds::provider_detail_from_value(provider.to_string(), body).map_err(failed)?;
    json_of(&detail)
}
