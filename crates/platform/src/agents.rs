//! The threads of T3 Code, from the database it keeps on this computer, and the limits it knows. Nothing is written there
//! directly; sending messages goes through T3 Code's own local `t3` CLI.
use crate::sqlite::Db;
use crate::util::{read as text, reg_text, system, utf16};
use smooth_core::agents::{ChatMessage, ChatRole, Project, ProviderOption, Row};
use std::ffi::CStr;
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The folder of T3 Code.
pub fn root() -> Option<PathBuf> {
    std::env::var_os("T3CODE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".t3")))
}
fn database(root: &Path) -> PathBuf {
    root.join(r"userdata\statev2.sqlite")
}

/// Changes whenever something was written, and costs next to nothing to ask for. `None` when T3 Code has
/// not been used on this computer.
pub fn stamp(root: &Path) -> Option<(u64, SystemTime)> {
    let db = database(root);
    // New entries go to a second file first, which is not there while the program is closed. The time
    // in the folder lags behind, only an open file tells the real one.
    let m = File::open(db.with_extension("sqlite-wal")).or_else(|_| File::open(&db)).ok()?.metadata().ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Only what has moved in the last days, and of a conversation nothing but its title. A message that was called off before
/// its turn leaves a run that never began, which says nothing about the one before it.
const THREADS: &CStr = c"
SELECT t.thread_id, t.title,
  (SELECT p.title FROM projection_projects p WHERE p.project_id = t.project_id),
  CASE json_extract(t.payload_json, '$.lineage.relationshipToParent')
    WHEN 'subagent' THEN json_extract(t.payload_json, '$.lineage.parentThreadId') END,
  r.run_id, r.status,
  EXISTS (SELECT 1 FROM orchestration_v2_projection_runs q WHERE q.thread_id = t.thread_id AND q.status = 'queued'),
  (SELECT q.kind FROM orchestration_v2_projection_runtime_requests q
    WHERE q.thread_id = t.thread_id AND q.status = 'pending' ORDER BY q.created_at DESC LIMIT 1),
  (SELECT json_extract(p.payload_json, '$.pendingBackgroundTasks') FROM orchestration_v2_projection_provider_threads p
    WHERE p.provider_thread_id = t.active_provider_thread_id)
FROM orchestration_v2_projection_threads t
LEFT JOIN orchestration_v2_projection_runs r ON r.run_id = (
  SELECT l.run_id FROM orchestration_v2_projection_runs l
  WHERE l.thread_id = t.thread_id AND l.status <> 'queued'
    AND NOT (l.status = 'cancelled' AND json_extract(l.payload_json, '$.startedAt') IS NULL) ORDER BY l.ordinal DESC LIMIT 1)
WHERE t.updated_at > strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-' || ?1 || ' days')
  AND t.archived_at IS NULL AND t.deleted_at IS NULL";

/// Recent non-subagent threads, newest first, regardless of age.
const RECENT_THREADS: &CStr = c"
SELECT t.thread_id, t.title,
  (SELECT p.title FROM projection_projects p WHERE p.project_id = t.project_id),
  CASE json_extract(t.payload_json, '$.lineage.relationshipToParent')
    WHEN 'subagent' THEN json_extract(t.payload_json, '$.lineage.parentThreadId') END,
  r.run_id, r.status,
  EXISTS (SELECT 1 FROM orchestration_v2_projection_runs q WHERE q.thread_id = t.thread_id AND q.status = 'queued'),
  (SELECT q.kind FROM orchestration_v2_projection_runtime_requests q
    WHERE q.thread_id = t.thread_id AND q.status = 'pending' ORDER BY q.created_at DESC LIMIT 1),
  (SELECT json_extract(p.payload_json, '$.pendingBackgroundTasks') FROM orchestration_v2_projection_provider_threads p
    WHERE p.provider_thread_id = t.active_provider_thread_id)
FROM orchestration_v2_projection_threads t
LEFT JOIN orchestration_v2_projection_runs r ON r.run_id = (
  SELECT l.run_id FROM orchestration_v2_projection_runs l
  WHERE l.thread_id = t.thread_id AND l.status <> 'queued' ORDER BY l.ordinal DESC LIMIT 1)
WHERE t.archived_at IS NULL AND t.deleted_at IS NULL
  AND COALESCE(json_extract(t.payload_json, '$.lineage.relationshipToParent'), '') <> 'subagent'
ORDER BY t.updated_at DESC
LIMIT ?1";

const PROJECTS: &CStr = c"
SELECT project_id, title, workspace_root
FROM projection_projects
WHERE deleted_at IS NULL AND archived_at IS NULL
ORDER BY pinned_at DESC, created_at DESC
LIMIT ?1";

const MESSAGES: &CStr = c"
SELECT message_id, role, streaming, COALESCE(json_extract(payload_json, '$.text'), '')
FROM orchestration_v2_projection_messages
WHERE thread_id = ?1 AND role IN ('user', 'assistant')
ORDER BY created_at DESC
LIMIT ?2";

fn parse_rows(rows: Vec<Vec<String>>) -> Option<Vec<Row>> {
    let row = |v: Vec<String>| {
        let [id, title, project, parent, run, status, queued, request, background] = <[String; 9]>::try_from(v).ok()?;
        Some(Row { id, title, project, parent, run, status, queued: queued == "1", request, background })
    };
    rows.into_iter().map(row).collect()
}

/// `None` when there is no such database, or one of a version this does not understand.
pub fn read(root: &Path) -> Option<Vec<Row>> {
    parse_rows(Db::open(&database(root))?.rows(THREADS, 2)?)
}

/// Most recent user threads, newest first (for the taskbar chat drawer).
pub fn read_recent(root: &Path, limit: i64) -> Option<Vec<Row>> {
    parse_rows(Db::open(&database(root))?.rows(RECENT_THREADS, limit)?)
}

/// Active T3 Code projects, for starting a new thread from the drawer.
pub fn read_projects(root: &Path) -> Option<Vec<Project>> {
    let rows = Db::open(&database(root))?.rows(PROJECTS, 12)?;
    rows.into_iter()
        .map(|v| {
            let [id, title, root] = <[String; 3]>::try_from(v).ok()?;
            Some(Project { id, title, root })
        })
        .collect()
}

/// Latest user/assistant messages for a single thread, in chronological order.
pub fn read_messages(root: &Path, thread_id: &str, limit: i64) -> Option<Vec<ChatMessage>> {
    let rows = Db::open(&database(root))?.rows_text(MESSAGES, thread_id, limit)?;
    let mut out = Vec::with_capacity(rows.len());
    for v in rows.into_iter().rev() {
        let [id, role, streaming, text] = <[String; 4]>::try_from(v).ok()?;
        let text = text.trim().to_string();
        if text.is_empty() && streaming != "1" {
            continue;
        }
        let role = if role == "user" { ChatRole::User } else { ChatRole::Assistant };
        out.push(ChatMessage { id, role, text, streaming: streaming == "1" });
    }
    Some(out)
}

/// Whether there is a T3 Code on this computer.
pub fn installed() -> bool {
    root().is_some_and(|r| r.join("userdata").is_dir())
}

/// Whether a live T3 Code server is currently running for `root`.
pub fn server_running(root: &Path) -> bool {
    root.join(r"userdata\server-runtime.json").is_file()
}

/// Finds T3 Code's installed `t3.cmd` launcher.
pub fn t3_cmd(root: &Path) -> Option<PathBuf> {
    let p = root.join(r"bin\t3.cmd");
    if p.is_file() {
        return Some(p);
    }
    None
}

fn run_t3(root: &Path, args: &[&str], stdin_body: &str) -> Result<String, String> {
    let cmd = t3_cmd(root).ok_or_else(|| "T3 Code has to be opened once first".to_string())?;
    // Started by its own name, so that what is in the arguments is quoted the way a batch file needs it.
    let mut c = Command::new(cmd);
    c.args(args);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW);
    let mut child = c.spawn().map_err(|e| format!("t3 could not be started: {e}"))?;
    if let Some(mut sin) = child.stdin.take() {
        let _ = sin.write_all(stdin_body.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| format!("t3: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if !err.is_empty() {
            err
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("t3 failed ({:?})", out.status.code())
        })
    }
}

/// Sends a message to an existing T3 Code thread via `t3 thread send <id> -`.
pub fn send_message(root: &Path, thread_id: &str, message: &str) -> Result<(), String> {
    run_t3(root, &["thread", "send", thread_id, "-"], message).map(|_| ())
}

const USED_MODELS: &CStr = c"
SELECT COALESCE(provider_instance_id, default_provider), COALESCE(json_extract(payload_json, '$.modelSelection.model'), '')
FROM orchestration_v2_projection_threads
WHERE deleted_at IS NULL AND COALESCE(json_extract(payload_json, '$.modelSelection.model'), '') <> ''
ORDER BY updated_at DESC
LIMIT ?1";

fn driver_label_and_default(driver: &str) -> (&'static str, &'static str) {
    match driver {
        "antigravity" => ("Antigravity", "gemini-4-neon"),
        "codex" => ("Codex", "gpt-6.3-astra"),
        "claudeAgent" => ("Claude", "claude-opus-5-6"),
        "cursor" => ("Cursor", "default"),
        "opencode" => ("OpenCode", "openai/gpt-5"),
        "copilot" => ("Copilot", "gpt-5"),
        _ => ("Agent", "default"),
    }
}

/// Configured T3 Code provider instances with their preferred model slug.
pub fn read_providers(root: &Path) -> Vec<ProviderOption> {
    let mut last_models = std::collections::HashMap::<String, String>::new();
    if let Some(rows) = Db::open(&database(root)).and_then(|db| db.rows(USED_MODELS, 40)) {
        for r in rows {
            if let Ok([pid, model]) = <[String; 2]>::try_from(r) {
                if !pid.is_empty() && !model.is_empty() {
                    last_models.entry(pid).or_insert(model);
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(raw) = std::fs::read_to_string(root.join(r"userdata\settings.json")) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(map) = val.get("providerInstances").and_then(|v| v.as_object()) {
                for (id, entry) in map {
                    if entry.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
                        continue;
                    }
                    let driver = entry.get("driver").and_then(|v| v.as_str()).unwrap_or(id.as_str());
                    let (def_label, def_model) = driver_label_and_default(driver);
                    let label = entry.get("displayName").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).unwrap_or_else(|| def_label.to_string());
                    let model = last_models.get(id).cloned().unwrap_or_else(|| def_model.to_string());
                    out.push(ProviderOption { id: id.clone(), label, model });
                }
            }
        }
    }
    // Stable friendly order: Antigravity, Codex, Claude, others.
    let rank = |id: &str| match id {
        "antigravity" => 0,
        "codex" => 1,
        "claudeAgent" => 2,
        _ => 3,
    };
    out.sort_by(|a, b| rank(&a.id).cmp(&rank(&b.id)).then_with(|| a.label.cmp(&b.label)));
    out
}

/// Starts a new T3 Code thread in `project_id` and returns the new `threadId`.
pub fn start_thread(root: &Path, project_id: &str, provider: Option<(&str, &str)>, message: &str) -> Result<String, String> {
    let mut args = vec!["thread", "start", project_id, "-", "--generate-title", "--json"];
    if let Some((pid, model)) = provider {
        if !pid.is_empty() && !model.is_empty() {
            args.push("--provider");
            args.push(pid);
            args.push("--model");
            args.push(model);
        }
    }
    let out = run_t3(root, &args, message)?;
    let v: serde_json::Value = serde_json::from_str(&out).map_err(|_| "t3 gave an answer that was not understood".to_string())?;
    v.get("threadId").and_then(|s| s.as_str()).map(|s| s.to_string()).ok_or_else(|| "t3 did not name the new thread".to_string())
}

/// The address that shows a thread in T3 Code.
pub fn link(root: &Path, thread: &str) -> Option<String> {
    let env = text(root.join(r"userdata\environment-id"))?;
    let e = smooth_core::search::encode;
    Some(format!("t3code://threads/{}/{}", e(env.trim()), e(thread)))
}

/// The files in which T3 Code keeps the state of its providers, one for each. `None` when it has not been used on this
/// computer. Takes a moment when it works in WSL. While nobody wants to see them, nothing is read.
pub fn limits(wanted: bool) -> Option<Vec<String>> {
    let root = root()?;
    let settings = root.join(r"userdata\desktop-settings.json");
    if !wanted {
        return (settings.exists() || root.join("caches").exists()).then(Vec::new);
    }
    let wsl = text(settings).and_then(|t| smooth_core::agents::wsl(&t));
    let here = if wsl.as_ref().is_some_and(|w| w.only) { None } else { files(&root.join("caches")) };
    let there = wsl.map(|w| in_wsl(w.distro));
    (here.is_some() || there.is_some()).then(|| here.into_iter().chain(there).flatten().collect())
}
fn files(dir: &Path) -> Option<Vec<String>> {
    let mut v: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v.iter().filter_map(text).collect())
}

/// Each file with a zero after it.
const CACHES: &str = r#"for f in "${T3CODE_HOME:-$HOME/.t3}"/caches/*.json; do cat "$f"; printf '\0'; done"#;
/// What was read there, and when it was last tried.
struct Kept {
    distro: String,
    files: Vec<String>,
    at: Instant,
}
/// Asked at most every five minutes, as it starts two programs.
fn in_wsl(distro: Option<String>) -> Vec<String> {
    static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
    let Some(distro) = distro.or_else(usual) else { return vec![] };
    let mut kept = KEPT.lock().unwrap();
    let mut files = match kept.take().filter(|k| k.distro == distro) {
        Some(k) if k.at.elapsed() < Duration::from_secs(290) => return kept.insert(k).files.clone(),
        Some(k) => k.files,
        None => vec![],
    };
    // To look into a distribution starts it. While it is off nothing changes there either.
    let runs = ask(&["--list", "--running", "--quiet"]).is_some_and(|b| utf16(&b).lines().any(|l| l.trim().eq_ignore_ascii_case(&distro)));
    if let Some(b) = runs.then(|| ask(&["-d", &distro, "--exec", "sh", "-c", CACHES])).flatten() {
        files = String::from_utf8_lossy(&b).split('\0').filter(|t| !t.is_empty()).map(String::from).collect();
    }
    kept.insert(Kept { distro, files, at: Instant::now() }).files.clone()
}
/// The distribution Windows takes when nobody says which.
fn usual() -> Option<String> {
    const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    let id = reg_text(HKEY_CURRENT_USER, LXSS, "DefaultDistribution")?;
    reg_text(HKEY_CURRENT_USER, &format!(r"{LXSS}\{id}"), "DistributionName")
}
/// What `wsl.exe` answers, if it does so in time, not at too great length, and all went well.
fn ask(args: &[&str]) -> Option<Vec<u8>> {
    const MOST: u64 = 8 << 20;
    // With that variable its own words would not be UTF-16.
    let mut c = Command::new(system("wsl.exe"));
    c.args(args).env_remove("WSL_UTF8").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut p = c.creation_flags(CREATE_NO_WINDOW).spawn().ok()?;
    let out = p.stdout.take()?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut b = vec![];
        let whole = out.take(MOST).read_to_end(&mut b).is_ok_and(|n| (n as u64) < MOST);
        let _ = tx.send(whole.then_some(b));
    });
    let b = rx.recv_timeout(Duration::from_secs(10)).ok().flatten();
    if b.is_none() {
        let _ = p.kill();
    }
    p.wait().ok()?.success().then_some(b?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_thread_goes_on_although_later_messages_were_called_off() {
        const BEGAN: &str = r#"{"startedAt":"T1"}"#;
        const NEVER: &str = r#"{"startedAt":null}"#;
        // Its runs in their order, and the one that counts.
        type Thread = (&'static str, &'static [(&'static str, &'static str)], &'static str);
        let threads: [Thread; 4] = [
            ("called off", &[("completed", BEGAN), ("running", BEGAN), ("cancelled", NEVER), ("cancelled", NEVER)], "running"),
            ("next one", &[("running", BEGAN), ("queued", NEVER)], "running"),
            // T3 Code was closed while it worked. That is not the end of the run before.
            ("cut short", &[("completed", BEGAN), ("cancelled", BEGAN)], "cancelled"),
            ("nothing yet", &[("cancelled", NEVER)], ""),
        ];
        let all: Vec<_> = threads.iter().map(|(id, ..)| format!("('{id}', '{id}', 'p', '{{}}', '', '9999', NULL, NULL)")).collect();
        let run = |id: &str, n: usize, (status, payload): &(&str, &str)| format!("('{id} {n}', '{id}', {n}, '{status}', '{payload}')");
        let runs: Vec<_> = threads.iter().flat_map(|(id, of, _)| of.iter().enumerate().map(move |(n, r)| run(id, n, r))).collect();
        let sql = format!(
            "WITH orchestration_v2_projection_threads(thread_id, title, project_id, payload_json, active_provider_thread_id, updated_at, archived_at, deleted_at) AS (VALUES {}),
             orchestration_v2_projection_runs(run_id, thread_id, ordinal, status, payload_json) AS (VALUES {}),
             projection_projects(project_id, title) AS (VALUES ('p', 'smooth')),
             orchestration_v2_projection_runtime_requests(thread_id, kind, status, created_at) AS (VALUES ('', '', '', '')),
             orchestration_v2_projection_provider_threads(provider_thread_id, payload_json) AS (VALUES ('-', '{{}}')) {}",
            all.join(","),
            runs.join(","),
            THREADS.to_str().unwrap()
        );
        let rows = Db::open(Path::new(":memory:")).unwrap().rows(&std::ffi::CString::new(sql).unwrap(), 2).unwrap();
        assert_eq!(rows.len(), threads.len());
        for (id, _, status) in threads {
            assert_eq!(rows.iter().find(|r| r[0] == id).unwrap()[5], status, "{id}");
        }
    }
    #[test]
    #[ignore = "needs T3 Code in WSL, and that it runs"]
    fn limits_come_out_of_wsl() {
        for v in [in_wsl(None), limits(true).unwrap()] {
            assert!(v.iter().any(|t| smooth_core::usage::t3(t).is_some()), "{} files", v.len());
        }
    }
}

#[cfg(test)]
mod chat_tests {
    use super::*;
    /// A stand-in for the launcher of T3 Code: it answers with what it was given.
    #[test]
    fn messages_go_through_the_launcher_whole() {
        let root = std::env::temp_dir().join(format!("smooth t3 & test {}", std::process::id()));
        std::fs::create_dir_all(root.join("bin")).unwrap();
        assert!(send_message(&root, "x", "hi").is_err());
        std::fs::write(root.join(r"bin\t3.cmd"), "@echo off\r\n>\"%~dp0args.txt\" echo(%*\r\nmore >\"%~dp0said.txt\"\r\necho {\"threadId\":\"new-1\"}\r\n").unwrap();
        let read = |n: &str| std::fs::read_to_string(root.join("bin").join(n)).unwrap();
        send_message(&root, "id-1", "a & b | \"c\" %PATH%").unwrap();
        assert!(read("args.txt").contains("thread") && read("args.txt").contains("id-1"));
        assert_eq!(read("said.txt").trim(), "a & b | \"c\" %PATH%");
        // Something that is a command to the prompt stays an argument.
        let evil = format!("p&echo.>{}", root.join("bad.txt").display());
        assert_eq!(start_thread(&root, &evil, Some(("claudeAgent", "claude[1m]")), "hello").unwrap(), "new-1");
        assert!(!root.join("bad.txt").exists());
        assert!(!server_running(&root) && read_messages(&root, "x", 5).is_none() && read_providers(&root).is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
