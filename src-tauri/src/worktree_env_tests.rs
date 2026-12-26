use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::*;

fn env_of(command: &Command, key: &str) -> Option<String> {
    command
        .get_envs()
        .find(|(name, _)| *name == key)
        .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
}

fn isolated(dir: &Path, global_body: &str) -> EnvView {
    let global = dir.join("global-gitconfig");
    std::fs::write(&global, global_body).unwrap();
    EnvView {
        extra_env: vec![
            (
                "GIT_CONFIG_GLOBAL".into(),
                global.to_string_lossy().into_owned(),
            ),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
        ],
        ..EnvView::default()
    }
}

fn temp_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
    };
    run(&["init", "-q", "-b", "main"]);
    run(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.invalid",
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "init",
    ]);
    dir
}

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn own_session_id() -> String {
    let out = Command::new("ps")
        .args(["-o", "sid=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn no_credential_prompt_variables_are_set_only_under_the_guard() {
    let repo = temp_repo();
    let view = isolated(repo.path(), "");

    assert_eq!(env_of(&git(), "GIT_TERMINAL_PROMPT"), None);
    let _guard = NoPrompt::for_cwd(Some(repo.path()), &view);
    let command = git();

    assert_eq!(
        env_of(&command, "GIT_TERMINAL_PROMPT").as_deref(),
        Some("0")
    );
    assert_eq!(
        env_of(&command, "SSH_ASKPASS_REQUIRE").as_deref(),
        Some("never")
    );
    assert_eq!(
        env_of(&command, "GCM_INTERACTIVE").as_deref(),
        Some("never")
    );
}

#[test]
fn the_guard_detaches_git_from_the_controlling_terminal() {
    let repo = temp_repo();
    let view = isolated(
        repo.path(),
        "[alias]\n\tsid = !ps -o sid= -p $$ | tr -d ' '\n",
    );
    let outside = {
        let _guard = NoPrompt::for_cwd(Some(repo.path()), &view);
        let out = git().arg("sid").current_dir(repo.path()).output().unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };

    assert!(!outside.is_empty());
    assert_ne!(
        outside,
        own_session_id(),
        "git runs in its own session under the guard"
    );
}

#[test]
fn no_ssh_prompt_and_a_user_setting_is_kept() {
    let repo = temp_repo();
    let ssh_of = |view: &EnvView| {
        let _guard = NoPrompt::for_cwd(Some(repo.path()), view);
        env_of(&git(), "GIT_SSH_COMMAND")
    };

    let added = ssh_of(&isolated(repo.path(), "")).expect("no SSH setting anywhere");
    assert!(added.contains("BatchMode=yes"), "{added}");

    let mut view = isolated(repo.path(), "");
    view.git_ssh_command = Some("ssh -i key".into());
    assert_eq!(ssh_of(&view), None, "GIT_SSH_COMMAND is the user's");

    let mut view = isolated(repo.path(), "");
    view.git_ssh = Some("/usr/bin/ssh-wrapper".into());
    assert_eq!(ssh_of(&view), None, "GIT_SSH is the user's");

    let global = isolated(repo.path(), "[core]\n\tsshCommand = ssh -F custom\n");
    assert_eq!(
        ssh_of(&global),
        None,
        "a global core.sshCommand is the user's"
    );

    let view = isolated(repo.path(), "");
    let status = Command::new("git")
        .args(["config", "core.sshCommand", "ssh -o X=1"])
        .current_dir(repo.path())
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        ssh_of(&view),
        None,
        "a repository core.sshCommand is the user's"
    );
}

#[test]
fn without_the_guard_git_carries_none_of_the_no_prompt_variables() {
    let command = git();

    for key in [
        "GIT_TERMINAL_PROMPT",
        "SSH_ASKPASS_REQUIRE",
        "GCM_INTERACTIVE",
        "GIT_SSH_COMMAND",
    ] {
        assert_eq!(env_of(&command, key), None, "{key}");
    }
}

#[test]
fn no_credential_prompt() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let server_stop = stop.clone();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        while !server_stop.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut buf = [0u8; 2048];
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                    let _ = stream.read(&mut buf);
                    let _ = stream.write_all(
                        b"HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });

    let repo = temp_repo();
    let status = Command::new("git")
        .args([
            "remote",
            "add",
            "origin",
            &format!("http://127.0.0.1:{port}/x.git"),
        ])
        .current_dir(repo.path())
        .status()
        .unwrap();
    assert!(status.success());
    let view = isolated(repo.path(), "");
    let cwd = repo.path().to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _guard = NoPrompt::for_cwd(Some(&cwd), &view);
        let prompt_variable = env_of(&git(), "GIT_TERMINAL_PROMPT");
        let _ = tx.send((prompt_variable, push(&cwd, "main")));
    });

    let (prompt_variable, outcome) = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the push did not return without a prompt");
    stop.store(true, Ordering::SeqCst);
    let _ = server.join();

    assert_eq!(prompt_variable.as_deref(), Some("0"));
    assert!(outcome.is_err());
}

fn deadline_in(seconds: u64) -> Instant {
    Instant::now() + Duration::from_secs(seconds)
}

#[test]
fn a_gh_stub_that_reads_stdin_gets_end_of_file_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let stub = script(dir.path(), "gh", "cat\necho done");

    let out = GhBin::new(stub)
        .with_deadline(deadline_in(5))
        .run(&["pr", "view"], dir.path())
        .unwrap();

    assert!(out.success);
    assert_eq!(out.stdout.trim(), "done");
}

#[test]
fn a_grandchild_holding_the_pipe_is_killed_with_the_group_at_the_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let stub = script(dir.path(), "gh", "(sleep 30) &\nsleep 30");
    let started = Instant::now();

    let out = GhBin::new(stub)
        .with_deadline(Instant::now() + Duration::from_millis(500))
        .run(&["pr", "list"], dir.path())
        .unwrap();

    assert!(out.timed_out);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn large_gh_output_completes() {
    let dir = tempfile::tempdir().unwrap();
    let body = "head -c 2097152 /dev/zero | tr '\\000' 'a'\nhead -c 2097152 /dev/zero | tr '\\000' 'b' >&2";
    let stub = script(dir.path(), "gh", body);
    let started = Instant::now();

    let limited = GhBin::new(&stub)
        .with_deadline(deadline_in(5))
        .run(&["pr", "diff"], dir.path())
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(limited.truncated);
    assert_eq!(limited.stdout.len(), 1024 * 1024 + 1);
    assert_eq!(limited.stderr.len(), 1024 * 1024 + 1);

    let unlimited = GhBin::new(&stub).run(&["pr", "diff"], dir.path()).unwrap();
    assert_eq!(unlimited.stdout.len(), 2 * 1024 * 1024);
    assert!(!unlimited.truncated);
}

#[test]
fn chained_gh_calls_share_one_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let stub = script(dir.path(), "gh", "sleep 2\necho ok");
    let budget = ReadBudget::start(Duration::from_secs(3));
    let started = Instant::now();

    let first = GhBin::new(&stub)
        .with_deadline(budget.deadline())
        .run(&["pr", "status"], dir.path())
        .unwrap();
    let second = GhBin::new(&stub)
        .with_deadline(budget.deadline())
        .run(&["pr", "checks"], dir.path())
        .unwrap();

    assert!(first.success && !first.timed_out);
    assert!(
        second.timed_out,
        "the second call is killed at the shared deadline"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn gh_under_the_guard_disables_prompts_and_detaches() {
    let dir = tempfile::tempdir().unwrap();
    let stub = script(
        dir.path(),
        "gh",
        "echo \"${GH_PROMPT_DISABLED:-unset}\"\necho \"$$ $(ps -o sid= -p $$ | tr -d ' ')\"",
    );
    let view = isolated(dir.path(), "");

    let under = {
        let _guard = NoPrompt::for_cwd(Some(dir.path()), &view);
        GhBin::new(&stub)
            .with_deadline(deadline_in(5))
            .run(&["pr", "view"], dir.path())
            .unwrap()
    };

    let mut lines = under.stdout.lines();
    assert_eq!(lines.next(), Some("1"));
    let mut ids = lines.next().unwrap_or_default().split_whitespace();
    let (pid, sid) = (ids.next().unwrap_or("a"), ids.next().unwrap_or("b"));
    assert_eq!(pid, sid, "the child leads its own session");
    let outside = GhBin::new(&stub).run(&["pr", "view"], dir.path()).unwrap();
    assert_eq!(outside.stdout.lines().next(), Some("unset"));
}

#[test]
fn gh_resolves_reports_a_missing_program_without_starting_one() {
    assert!(!GhBin::new("/nonexistent-dir/gh").resolves());
    let dir = tempfile::tempdir().unwrap();
    let stub = script(dir.path(), "gh", "exit 0");
    assert!(GhBin::new(stub).resolves());
}

fn rust_sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs")
            && !path.to_string_lossy().ends_with("_tests.rs")
        {
            found.push(path);
        }
    }
}

#[test]
fn gh_is_spawned_only_through_gh_bin_and_one_subprocess_runner_exists() {
    for source in [
        include_str!("worktree.rs"),
        include_str!("commands/ship_pr.rs"),
    ] {
        let direct = source.matches("Command::new(\"gh\")").count();
        assert_eq!(direct, 0, "a direct gh spawn bypasses GhBin");
    }

    let mut files = Vec::new();
    rust_sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let runners: usize = files
        .iter()
        .map(|file| {
            std::fs::read_to_string(file)
                .unwrap()
                .matches("fn kill_group(")
                .count()
        })
        .sum();
    assert_eq!(runners, 1, "every runner must share one kill_group");
}
