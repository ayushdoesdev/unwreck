//! CLI contract: hooks exit 0 with empty stdout even on bad JSON.
use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_unwreck"))
}

#[test]
fn hook_malformed_exits_zero_empty_stdout() {
    let mut child = bin()
        .args(["hook", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"{").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty(), "stdout must stay empty for agents");
}

#[test]
fn hook_docs_fixture_exits_zero_empty_stdout() {
    let payload = include_str!("../../unwreck-hooks/fixtures/docs/claude-UserPromptSubmit.json");
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("r");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(repo.join("a.rs"), b"fn a(){}").unwrap();
    let mut child = bin()
        .current_dir(&repo)
        .env("UNWRECK_DIR", tmp.path().join("store"))
        .args(["hook", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty());
}

#[cfg(unix)]
#[test]
fn run_wraps_a_command_without_hooks() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("r");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(repo.join("a.rs"), b"fn a(){}").unwrap();
    let st = bin()
        .current_dir(&repo)
        .env("UNWRECK_DIR", tmp.path().join("store"))
        .args([
            "run",
            "--quiet-ms",
            "50",
            "--",
            "sh",
            "-c",
            "echo hi > out.txt",
        ])
        .status()
        .unwrap();
    assert!(st.success());
    assert_eq!(
        std::fs::read_to_string(repo.join("out.txt"))
            .unwrap()
            .trim(),
        "hi"
    );
}

fn hook_json(agent: &str, repo: &std::path::Path, store: &std::path::Path, json: &str) {
    let mut child = bin()
        .current_dir(repo)
        .env("UNWRECK_DIR", store)
        .args(["hook", agent])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(json.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn hook_codex_shell_pretool_fixture_exits_zero_empty_stdout() {
    let payload = include_str!("../../unwreck-hooks/fixtures/docs/codex-PreToolUse-Bash.json");
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("r");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(repo.join("a.rs"), b"fn a(){}").unwrap();
    hook_json("codex", &repo, &tmp.path().join("store"), payload);
}

#[test]
fn diff_no_args_is_last_turn_start_vs_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("r");
    let store = tmp.path().join("store");
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::write(repo.join("src/a.rs"), b"old").unwrap();
    hook_json(
        "claude",
        &repo,
        &store,
        r#"{"hook_event_name":"UserPromptSubmit","prompt_id":"p1","prompt":"go"}"#,
    );
    std::fs::write(repo.join("src/a.rs"), b"new").unwrap();
    std::fs::write(repo.join("src/b.rs"), b"added").unwrap();
    hook_json(
        "claude",
        &repo,
        &store,
        r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"echo"}}"#,
    );
    let out = bin()
        .current_dir(&repo)
        .env("UNWRECK_DIR", &store)
        .arg("diff")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("src/a.rs"), "{text}");
    assert!(text.contains("src/b.rs"), "{text}");
    let out_n = bin()
        .current_dir(&repo)
        .env("UNWRECK_DIR", &store)
        .args(["diff", "1"])
        .output()
        .unwrap();
    assert_eq!(out_n.stdout, out.stdout);
    let out_nm = bin()
        .current_dir(&repo)
        .env("UNWRECK_DIR", &store)
        .args(["diff", "1", "2"])
        .output()
        .unwrap();
    assert!(out_nm.status.success());
    let nm = String::from_utf8_lossy(&out_nm.stdout);
    assert!(nm.contains("src/a.rs") || nm.contains("src/b.rs"), "{nm}");
    let help = bin().args(["diff", "--help"]).output().unwrap();
    let h = String::from_utf8_lossy(&help.stdout);
    assert!(h.contains("last turn-start"), "{h}");
    assert!(h.contains("unwreck diff 12"), "{h}");
}

fn run_cli(repo: &std::path::Path, store: &std::path::Path, args: &[&str]) -> String {
    let out = bin()
        .current_dir(repo)
        .env("UNWRECK_DIR", store)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn stats_does_not_create_a_store() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let store = tmp.path().join("store");
    std::fs::create_dir(&repo).unwrap();

    let json = run_cli(&repo, &store, &["stats", "--json"]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json).unwrap(),
        serde_json::json!({
            "snapshots": 0,
            "pinned": 0,
            "disk_bytes": 0,
            "packs": 0,
            "pack_bytes": 0,
            "loose_objects": 0,
        })
    );
    let human = run_cli(&repo, &store, &["stats"]);
    assert!(human.contains("Snapshots: 0"), "{human}");
    assert!(human.contains("Store size: 0 bytes"), "{human}");
    assert!(!store.exists());
    assert_eq!(std::fs::read_dir(&repo).unwrap().count(), 0);
}

#[test]
fn stats_is_read_only_and_reports_pins() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let store = tmp.path().join("store");
    std::fs::create_dir(&repo).unwrap();
    std::fs::write(repo.join("hello.txt"), b"hello").unwrap();
    let run = |args: &[&str]| run_cli(&repo, &store, args);
    run(&["snap", "-m", "first"]);
    run(&["pin", "1"]);

    // A normal store open would recreate tmp and reset directory permissions.
    let project = std::fs::read_dir(store.join("projects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::remove_dir(project.join("tmp")).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&project, std::fs::Permissions::from_mode(0o500)).unwrap();

    let json = run(&["stats", "--json"]);
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["snapshots"], 1);
    assert_eq!(value["pinned"], 1);
    assert_eq!(value["packs"], 1);
    assert_eq!(value["loose_objects"], 0);
    let pack_bytes = value["pack_bytes"].as_u64().unwrap();
    assert!(pack_bytes > 0);
    assert!(value["disk_bytes"].as_u64().unwrap() >= pack_bytes);

    let human = run(&["stats"]);
    assert!(human.contains("Snapshots: 1"), "{human}");
    assert!(human.contains("Pinned: 1"), "{human}");
    assert_eq!(run(&["stats", "--json"]), json);
    assert!(!project.join("tmp").exists());
    #[cfg(unix)]
    {
        let mode = std::fs::metadata(&project).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o500);
    }

    // log uses the normal store open, so check the filesystem before running it.
    assert_eq!(run(&["log"]).lines().count(), 1);
}
