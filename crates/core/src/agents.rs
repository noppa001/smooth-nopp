//! What agents are doing. Those of T3 Code and OpenCode are worked out from their own records here, those of GitHub Copilot in `copilot`.
use crate::config::Agents;
use serde_json::Value;

/// The program an agent works in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maker {
    #[default]
    T3,
    Copilot,
    OpenCode,
}
impl Maker {
    pub const ALL: [Maker; 3] = [Maker::T3, Maker::Copilot, Maker::OpenCode];
    pub fn name(self) -> &'static str {
        self.apps()[0]
    }
    /// The apps that show its agents. OpenChamber lets OpenCode do the work.
    pub fn apps(self) -> &'static [&'static str] {
        match self {
            Maker::T3 => &["T3 Code"],
            Maker::Copilot => &["GitHub Copilot"],
            Maker::OpenCode => &["OpenCode", "OpenChamber"],
        }
    }
}

/// One thread the way its program keeps it. What does not apply is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub project: String,
    /// The thread that started this one to do a part of its work.
    pub parent: String,
    /// The last run that has begun, and how it is going.
    pub run: String,
    pub status: String,
    /// Another message is waiting for its turn.
    pub queued: bool,
    /// What kind of answer it asks for.
    pub request: String,
    /// Work that goes on after the run, as JSON.
    pub background: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Stopped by the user, or never started.
    Idle,
    Working,
    /// It has asked something.
    Question,
    /// It wants to do something it may not do by itself.
    Approval,
    Done,
    Failed,
}
impl Phase {
    /// Nothing happens until the user does something.
    pub fn waits(self) -> bool {
        matches!(self, Phase::Question | Phase::Approval)
    }
    pub fn wanted(self, by: Agents) -> bool {
        match by {
            Agents::Off => false,
            Agents::Needed => self.waits() || self == Phase::Failed,
            Agents::All => self.waits() || matches!(self, Phase::Failed | Phase::Done),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub title: String,
    pub project: String,
    pub run: String,
    pub phase: Phase,
    pub by: Maker,
    /// The process that runs it and those that started that one, the nearest first, if they are known.
    pub within: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    pub id: String,
    pub role: ChatRole,
    pub text: String,
    pub streaming: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub title: String,
    pub root: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderOption {
    pub id: String,
    pub label: String,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MsgBlock {
    Text(String),
    Code(String),
}

/// Splits a Markdown reply into prose blocks and fenced code blocks for rich chat bubbles.
pub fn parse_markdown_blocks(raw: &str) -> Vec<MsgBlock> {
    let mut blocks = Vec::new();
    let mut cur = String::new();
    let mut in_code = false;
    let mut blank_run = 0usize;

    let flush = |blocks: &mut Vec<MsgBlock>, buf: &mut String, code: bool| {
        let s = if code { buf.trim_matches('\n').to_string() } else { buf.trim().to_string() };
        buf.clear();
        if !s.is_empty() {
            blocks.push(if code { MsgBlock::Code(s) } else { MsgBlock::Text(s) });
        }
    };

    for line in raw.replace("\r\n", "\n").lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            flush(&mut blocks, &mut cur, in_code);
            in_code = !in_code;
            blank_run = 0;
            continue;
        }
        if in_code {
            if !cur.is_empty() {
                cur.push('\n');
            }
            cur.push_str(line);
            continue;
        }
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !cur.is_empty() {
                cur.push('\n');
            }
            continue;
        }
        blank_run = 0;
        if !cur.is_empty() {
            cur.push('\n');
        }
        let mut s = trimmed;
        if let Some(rest) = s.strip_prefix("### ").or_else(|| s.strip_prefix("## ")).or_else(|| s.strip_prefix("# ")) {
            s = rest.trim();
        } else if let Some(rest) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
            cur.push_str("• ");
            s = rest;
        } else if s == "---" || s == "***" {
            cur.push_str("────────");
            continue;
        }
        cur.push_str(&strip_inline_md(s));
    }
    flush(&mut blocks, &mut cur, in_code);
    blocks
}

/// Makes Markdown replies easy to scan in DirectWrite chat bubbles without losing structure.
pub fn clean_markdown(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_code = false;
    let mut blank_run = 0usize;
    for line in raw.replace("\r\n", "\n").lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            blank_run = 0;
            continue;
        }
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !out.is_empty() {
                out.push('\n');
            }
            continue;
        }
        blank_run = 0;
        if !out.is_empty() {
            out.push('\n');
        }
        if in_code {
            out.push_str("  ");
            out.push_str(line);
            continue;
        }
        let mut s = trimmed;
        if let Some(rest) = s.strip_prefix("### ").or_else(|| s.strip_prefix("## ")).or_else(|| s.strip_prefix("# ")) {
            s = rest.trim();
        } else if let Some(rest) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
            out.push_str("• ");
            s = rest;
        } else if s == "---" || s == "***" {
            out.push_str("────────");
            continue;
        }
        out.push_str(&strip_inline_md(s));
    }
    out.trim().to_string()
}

fn strip_inline_md(s: &str) -> String {
    // Convert [label](url) to label, then strip ** / ` wrappers cleanly.
    let bytes = s.as_bytes();
    let mut unlinked = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(close_b) = s[i + 1..].find("](") {
                let label_end = i + 1 + close_b;
                if let Some(close_p) = s[label_end + 2..].find(')') {
                    let label = &s[i + 1..label_end];
                    unlinked.push_str(label);
                    i = label_end + 2 + close_p + 1;
                    continue;
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        unlinked.push(ch);
        i += ch.len_utf8();
    }
    unlinked.replace("**", "").replace("__", "").replace('`', "")
}

/// The same rules T3 Code itself goes by.
fn phase(r: &Row) -> Phase {
    match r.request.as_str() {
        "user_input" => return Phase::Question,
        "" | "auth_refresh" => {}
        _ => return Phase::Approval,
    }
    let tasks = serde_json::from_str::<Value>(&r.background).ok();
    let tasks = tasks.as_ref().and_then(Value::as_array).map_or(&[][..], |a| a);
    let is = |t: &Value, k: &str| t[k].as_bool() == Some(true);
    if tasks.iter().any(|t| is(t, "needsUserAction")) {
        return Phase::Question;
    }
    // A command left running does not keep a thread from being done, a helper does.
    let more = r.queued || tasks.iter().any(|t| is(t, "awaited") || matches!(t["kind"].as_str(), Some("subagent" | "background_task")));
    match r.status.as_str() {
        "preparing" | "starting" | "running" | "waiting" => Phase::Working,
        "completed" if more => Phase::Working,
        "completed" => Phase::Done,
        "failed" => Phase::Failed,
        _ => Phase::Idle,
    }
}

/// The threads the user has started. When a helper of one of them waits, the thread does.
pub fn agents(rows: &[Row], by: Maker) -> Vec<Agent> {
    let agent = |r: &Row| Agent { id: r.id.clone(), title: r.title.trim().into(), project: r.project.clone(), run: r.run.clone(), phase: phase(r), by, within: vec![] };
    let mut out: Vec<Agent> = rows.iter().filter(|r| r.parent.is_empty()).map(agent).collect();
    for r in rows.iter().filter(|r| !r.parent.is_empty()) {
        let asks = phase(r);
        if !asks.waits() {
            continue;
        }
        let mut top = r;
        // Helpers can have helpers. Not more often than there are rows, whatever is written there.
        for _ in 0..rows.len() {
            match rows.iter().find(|p| p.id == top.parent) {
                Some(p) => top = p,
                None => break,
            }
        }
        if let Some(a) = out.iter_mut().find(|a| a.id == top.id && a.phase == Phase::Working) {
            a.phase = asks;
        }
    }
    out
}

/// Where T3 Code works when that is not Windows itself, by its `desktop-settings.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Wsl {
    /// `None` is the one Windows takes when nobody says which.
    pub distro: Option<String>,
    /// Nothing runs on the side of Windows, what is there was left behind.
    pub only: bool,
}
pub fn wsl(settings: &str) -> Option<Wsl> {
    let v: Value = serde_json::from_str(settings).ok()?;
    let on = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
    let distro = v.get("wslDistro").and_then(Value::as_str).filter(|d| !d.is_empty()).map(String::from);
    on("wslBackendEnabled").then(|| Wsl { distro, only: on("wslOnly") })
}

/// What the user may want to hear about since the last look. That a thread seen for the first time is over is no news:
/// it has only been renamed or opened again. That it waits for the user is.
pub fn news<'a>(was: &[Agent], now: &'a [Agent]) -> Vec<&'a Agent> {
    now.iter()
        .filter(|a| {
            let before = was.iter().find(|b| b.id == a.id);
            match a.phase {
                Phase::Idle | Phase::Working => false,
                Phase::Question | Phase::Approval => before.is_none_or(|b| b.phase != a.phase),
                Phase::Done | Phase::Failed => before.is_some_and(|b| b.run != a.run || b.phase == Phase::Working || b.phase.waits()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: &str, status: &str) -> Row {
        Row { id: id.into(), title: format!("{id} "), run: "1".into(), status: status.into(), ..Default::default() }
    }
    fn one(r: Row) -> Phase {
        agents(&[r], Maker::T3)[0].phase
    }
    #[test]
    fn each_state_has_its_meaning() {
        for (s, p) in [("running", Phase::Working), ("waiting", Phase::Working), ("completed", Phase::Done), ("failed", Phase::Failed), ("interrupted", Phase::Idle), ("", Phase::Idle)] {
            assert_eq!(one(row("a", s)), p, "{s}");
        }
        assert_eq!(one(Row { request: "user_input".into(), ..row("a", "running") }), Phase::Question);
        assert_eq!(one(Row { request: "command".into(), ..row("a", "running") }), Phase::Approval);
        assert_eq!(one(Row { request: "auth_refresh".into(), ..row("a", "running") }), Phase::Working);
    }
    #[test]
    fn it_is_not_done_while_something_goes_on() {
        let with = |b: &str| one(Row { background: b.into(), ..row("a", "completed") });
        assert_eq!(one(Row { queued: true, ..row("a", "completed") }), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"subagent"}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","awaited":true}]"#), Phase::Working);
        assert_eq!(with(r#"[{"taskId":"x","kind":"command","needsUserAction":true}]"#), Phase::Question);
        for quiet in [r#"[{"taskId":"x","kind":"command"}]"#, "[]", "null", "", "{", r#"{"kind":"subagent"}"#] {
            assert_eq!(with(quiet), Phase::Done, "{quiet}");
        }
    }
    #[test]
    fn a_helper_speaks_through_its_thread() {
        let asks = Row { parent: "b".into(), request: "command".into(), ..row("c", "running") };
        let v = agents(&[row("a", "running"), Row { parent: "a".into(), ..row("b", "running") }, asks.clone()], Maker::T3);
        assert_eq!((v.len(), v[0].phase, v[0].title.as_str()), (1, Phase::Approval, "a"));
        // One that goes in circles.
        assert!(agents(&[Row { parent: "c".into(), ..row("b", "running") }, asks], Maker::T3).is_empty());
    }
    #[test]
    fn it_can_work_in_a_distribution() {
        let of = |distro: Option<&str>, only| Some(Wsl { distro: distro.map(String::from), only });
        assert_eq!(wsl(r#"{"wslBackendEnabled":true,"wslDistro":"Ubuntu","wslOnly":true}"#), of(Some("Ubuntu"), true));
        assert_eq!(wsl(r#"{"wslBackendEnabled":true,"wslDistro":null}"#), of(None, false));
        // T3 Code stays on Windows unless the first of the two is on as well.
        for off in [r#"{"wslBackendEnabled":false,"wslDistro":"Ubuntu","wslOnly":true}"#, r#"{"wslOnly":true}"#, "{}", "[]", "", r#"{"wslBackendEnabled":"true"}"#] {
            assert_eq!(wsl(off), None, "{off}");
        }
    }
    #[test]
    fn only_changes_are_news() {
        let v = |s: &str, run: &str| agents(&[Row { run: run.into(), ..row("a", s) }], Maker::T3);
        let phases = |was: &[Agent], now: &[Agent]| news(was, now).iter().map(|a| a.phase).collect::<Vec<_>>();
        assert_eq!(phases(&v("running", "1"), &v("completed", "1")), [Phase::Done]);
        assert_eq!(phases(&v("completed", "1"), &v("completed", "2")), [Phase::Done], "it was over before the next look");
        assert_eq!(phases(&v("completed", "1"), &v("completed", "1")), []);
        assert_eq!(phases(&[], &v("completed", "1")), []);
        assert_eq!(phases(&v("running", "1"), &v("interrupted", "1")), []);
        let asks = agents(&[Row { request: "user_input".into(), ..row("a", "running") }], Maker::T3);
        assert_eq!(phases(&v("running", "1"), &asks), [Phase::Question]);
        assert_eq!(phases(&[], &asks), [Phase::Question], "it began and asked between two looks");
        assert_eq!(phases(&asks, &asks), []);
        assert!(!Phase::Done.wanted(Agents::Needed) && Phase::Done.wanted(Agents::All) && !Phase::Question.wanted(Agents::Off));
    }
    #[test]
    fn clean_markdown_strips_noise_and_keeps_structure() {
        let src = "### Titre\n\n- **Point 1** dans [app.rs](file:///C:/app.rs)\n- `code` simple\n\n```rust\nlet x = 1;\n```\n";
        assert_eq!(clean_markdown(src), "Titre\n\n• Point 1 dans app.rs\n• code simple\n\n  let x = 1;");
        let blocks = parse_markdown_blocks(src);
        assert_eq!(blocks, vec![MsgBlock::Text("Titre\n\n• Point 1 dans app.rs\n• code simple".into()), MsgBlock::Code("let x = 1;".into()),]);
    }
}
