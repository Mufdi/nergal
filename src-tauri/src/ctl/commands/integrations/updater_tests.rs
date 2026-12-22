use serde_json::json;

use super::ports::AppPort;
use super::support::{Ig, script_release};
use crate::ctl::commands::git_files_support::{ON, caller, reason};

const ASSET: &str = "Nergal_0.6.0_amd64.deb";

fn write_log(ig: &Ig, text: &str) {
    std::fs::create_dir_all(ig.fake.paths.log.parent().unwrap()).unwrap();
    std::fs::write(&ig.fake.paths.log, text).unwrap();
}

async fn diagnostics(ig: &Ig) -> String {
    let out = ig.run(&caller("S1"), "system.diagnostics", json!({})).await;
    assert_eq!(out["ok"], true, "{out}");
    out["result"].to_string()
}

async fn checked() -> Ig {
    let ig = Ig::new(ON);
    script_release(&ig.fake, &[ASSET, "Nergal_0.6.0_x86_64.AppImage"]);
    let out = ig.run(&caller("S1"), "updater.check", json!({})).await;
    assert_eq!(out["ok"], true, "{out}");
    ig
}

#[tokio::test]
async fn the_check_lists_the_assets_and_remembers_them_without_asking() {
    let ig = checked().await;

    assert_eq!(ig.gf.prompts(), 0);
    let names: Vec<String> = ig
        .fake
        .app
        .checked_assets()
        .into_iter()
        .map(|asset| asset.name)
        .collect();
    assert!(names.contains(&ASSET.to_string()), "{names:?}");
}

#[tokio::test]
async fn a_download_needs_a_checked_asset() {
    let ig = Ig::new(ON);

    let out = ig
        .run(&caller("S1"), "updater.download", json!({"asset": ASSET}))
        .await;

    assert_eq!(reason(&out), "unknown_asset", "{out}");
    assert_eq!(ig.fake.http.requested(), 0);
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn a_url_is_not_an_accepted_argument() {
    let ig = checked().await;

    let out = ig
        .run(
            &caller("S1"),
            "updater.download",
            json!({"url": "https://github.com/example-org/example-app/releases/download/v0.6.0/x.deb"}),
        )
        .await;

    assert_eq!(reason(&out), "invalid_args", "{out}");
}

#[tokio::test]
async fn a_download_asks_before_any_byte_and_writes_only_after_allow() {
    let ig = checked().await;
    let requests_after_check = ig.fake.http.requested();
    ig.gf.deny();

    let denied = ig
        .run(&caller("S1"), "updater.download", json!({"asset": ASSET}))
        .await;

    assert_eq!(ig.gf.prompts(), 1, "{denied}");
    assert_eq!(reason(&denied), "confirmation_denied", "{denied}");
    assert_eq!(ig.fake.http.requested(), requests_after_check);
    assert!(!ig.fake.paths.downloads.join(ASSET).exists());

    ig.gf.allow();
    let allowed = ig
        .run(&caller("S1"), "updater.download", json!({"asset": ASSET}))
        .await;

    assert_eq!(allowed["ok"], true, "{allowed}");
    assert_eq!(ig.fake.http.downloaded().len(), 1);
    assert!(ig.fake.paths.downloads.join(ASSET).exists());
}

#[tokio::test]
async fn diagnostics_hide_the_home_directory() {
    let ig = Ig::new(ON);
    let home = ig.gf.dirs.home.to_string_lossy().into_owned();
    write_log(&ig, &format!("opened {home}/work\n"));

    let text = diagnostics(&ig).await;

    assert!(text.contains("~/work"), "{text}");
    assert!(!text.contains(&home), "{text}");
}

#[tokio::test]
async fn diagnostics_mask_secrets() {
    let ig = Ig::new(ON);
    write_log(&ig, "auth token=abc123 ok\n");

    let text = diagnostics(&ig).await;

    assert!(text.contains("token=***"), "{text}");
    assert!(!text.contains("abc123"), "{text}");
}

#[tokio::test]
async fn diagnostics_mask_the_other_shapes() {
    let ig = Ig::new(ON);
    write_log(
        &ig,
        "token: abc123\n{\"api_key\":\"abc123\"}\nAuthorization: Bearer abc123\nghp_abc123def\n",
    );

    let text = diagnostics(&ig).await;

    assert!(!text.contains("abc123"), "{text}");
    assert!(!text.contains("ghp_abc123def"), "{text}");
}

#[tokio::test]
async fn an_unknown_provider_is_refused_without_a_request() {
    let ig = Ig::new(ON);

    let out = ig
        .run(
            &caller("S1"),
            "provider.status",
            json!({"provider": "nope"}),
        )
        .await;

    assert_eq!(reason(&out), "unknown_provider", "{out}");
    assert_eq!(ig.fake.http.requested(), 0);
}

#[tokio::test]
async fn the_claude_provider_returns_the_parsed_detail_from_a_scripted_response() {
    let ig = Ig::new(ON);
    ig.fake.http.script_json(
        "status.claude.com",
        json!({
            "page": {"name": "Claude", "url": "https://status.example.invalid"},
            "status": {"indicator": "minor", "description": "Partially degraded"},
            "components": [{"name": "API", "status": "degraded_performance"}],
            "incidents": [],
        }),
    );

    let out = ig
        .run(
            &caller("S1"),
            "provider.status",
            json!({"provider": "claude"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["indicator"], "minor", "{out}");
    assert!(out["result"].to_string().contains("API"), "{out}");
    assert_eq!(ig.gf.prompts(), 0);
}

#[tokio::test]
async fn diagnostics_mask_quoted_and_scheme_forms() {
    let ig = Ig::new(ON);
    write_log(
        &ig,
        "{\"Authorization\":\"Bearer abc123\"}\nAuthorization: token abc123\npassword: \"two words\"\n\\\"api_key\\\":\\\"abc123\\\"\n",
    );

    let text = diagnostics(&ig).await;

    assert!(!text.contains("abc123"), "{text}");
    assert!(!text.contains("two"), "{text}");
    assert!(!text.contains("words"), "{text}");
    assert!(text.contains("Authorization: token ***"), "{text}");
}
