use serde_json::json;

use super::git_files_support::*;

fn setup(control: crate::config::AgentControlConfig) -> (Gf, std::path::PathBuf) {
    let gf = Gf::new(control);
    let repo = gf.workspace("W1");
    gf.session("S1", "W1");
    git(&repo, &["checkout", "-q", "-b", "other"]);
    std::fs::write(repo.join("a.txt"), "theirs\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "theirs"]);
    git(&repo, &["checkout", "-q", "main"]);
    std::fs::write(repo.join("a.txt"), "ours\n").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "ours"]);
    let merge = std::process::Command::new("git")
        .args(["merge", "other"])
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(!merge.status.success());
    (gf, repo)
}

#[tokio::test]
async fn resolve_asks_while_free_mode_is_off() {
    let (gf, repo) = setup(ON);
    gf.deny();

    let out = gf
        .run(
            &caller("S1"),
            "conflict.resolve",
            json!({"path": "a.txt", "merged": "fixed\n"}),
        )
        .await;

    assert_eq!(reason(&out), "confirmation_denied", "{out}");
    let text = std::fs::read_to_string(repo.join("a.txt")).unwrap();
    assert!(text.contains("<<<<<<<"), "{text}");
}

#[tokio::test]
async fn resolve_in_free_mode_stages_the_file() {
    let (gf, repo) = setup(FREE);

    let out = gf
        .run(
            &caller("S1"),
            "conflict.resolve",
            json!({"path": "a.txt", "merged": "fixed\n"}),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(
        std::fs::read_to_string(repo.join("a.txt")).unwrap(),
        "fixed\n"
    );
    assert_eq!(out["result"]["remaining"], json!([]));
}

#[tokio::test]
async fn path_escape_is_refused() {
    let (gf, repo) = setup(ON);

    let out = gf
        .run(
            &caller("S1"),
            "conflict.resolve",
            json!({"path": "../outside.txt", "merged": "x"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert_eq!(gf.prompts(), 0);
    assert!(!repo.parent().unwrap().join("outside.txt").exists());
}

#[tokio::test]
async fn resolve_inside_git_dir_is_refused() {
    let (gf, repo) = setup(ON);

    let out = gf
        .run(
            &caller("S1"),
            "conflict.resolve",
            json!({"path": ".git/MERGE_MSG", "merged": "x"}),
        )
        .await;

    assert_eq!(reason(&out), "path_denied", "{out}");
    assert_ne!(
        std::fs::read_to_string(repo.join(".git/MERGE_MSG")).unwrap_or_default(),
        "x"
    );
}

#[tokio::test]
async fn versions_of_a_conflicted_file() {
    let (gf, _repo) = setup(ON);

    let out = gf
        .run(&caller("S1"), "conflict.versions", json!({"path": "a.txt"}))
        .await;

    assert_eq!(out["ok"], true, "{out}");
    assert_eq!(out["result"]["ours"], "ours\n");
    assert_eq!(out["result"]["theirs"], "theirs\n");
}

#[tokio::test]
async fn conflict_prompt_builds_the_same_text_as_the_ui_command() {
    let (gf, _repo) = setup(ON);

    let out = gf
        .run(
            &caller("S1"),
            "conflict.prompt",
            json!({
                "path": "a.txt", "ours": "o", "theirs": "t",
                "original_merged": "m", "intent": "keep both"
            }),
        )
        .await;

    assert_eq!(out["ok"], true, "{out}");
    let prompt = out["result"]["prompt"].as_str().unwrap();
    assert!(
        prompt.starts_with("Resolve the merge conflict in `a.txt`"),
        "{prompt}"
    );
    assert!(
        prompt.contains("My intent for this resolution:\nkeep both"),
        "{prompt}"
    );
    assert!(
        prompt.contains("--- ours (HEAD version) ---\n```\no\n```"),
        "{prompt}"
    );
}
