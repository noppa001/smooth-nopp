//! Finding files through the Windows Search Index (`SYSTEMINDEX`) via `Search.CollatorDSO`,
//! with a warm reusable COM connection, WinRT `Storage::Search` fallback, and a fast
//! cancellable bounded scan of user folders for systems where `%USERPROFILE%` is unindexed.
mod everything;
pub use everything::search as everything;

use std::collections::{HashSet, VecDeque};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE};
use windows::Win32::System::Com::{CLSIDFromProgID, CoCreateInstance, IDispatch, CLSCTX_INPROC_SERVER, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPPARAMS};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::System::Variant::{VariantClear, VARIANT, VT_BSTR, VT_EMPTY, VT_I2, VT_I4, VT_UI4};

/// Somebody watches a folder for as long as this is kept.
pub struct Watch(Arc<OwnedHandle>);
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(HANDLE(self.0.as_raw_handle()));
        }
    }
}
/// Reports whenever something in a folder is written, renamed or deleted; sleeps in between.
pub fn watch(dir: &std::path::Path, mut post: impl FnMut() + Send + 'static) -> Option<Watch> {
    let end = Arc::new(unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, true, false, None).ok()?.0) });
    let (dir, kept) = (HSTRING::from(dir.as_os_str()), Watch(end.clone()));
    crate::util::thread("files-watch", move || unsafe {
        let Ok(h) = FindFirstChangeNotificationW(&dir, false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE) else { return };
        while WaitForMultipleObjects(&[HANDLE(end.as_raw_handle()), h], false, INFINITE).0 == WAIT_OBJECT_0.0 + 1 {
            // Asked for again first, so that nothing is missed in between.
            let more = FindNextChangeNotification(h).is_ok();
            post();
            if !more {
                break;
            }
        }
        let _ = FindCloseChangeNotification(h);
    });
    Some(kept)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
    /// True when Windows matched indexed content/metadata rather than the file name.
    pub content: bool,
}

/// Noise paths that clutter results, duplicate installed apps, or live inside AppData.
const OF_NO_USE: [&str; 6] = [r"\appdata\", r"\start menu\", r"\node_modules\", r"\__pycache__\", r"\$recycle.bin\", r"\desktop.ini"];

/// Directories skipped during the bounded unindexed fallback scan.
const SKIP_DIRS: [&str; 19] = [
    "appdata",
    "node_modules",
    "target",
    "venv",
    "__pycache__",
    "dist",
    "build",
    "winsxs",
    "temp",
    "cache",
    "code cache",
    "gpucache",
    "crashdumps",
    "blob_storage",
    "dawncache",
    "shadercache",
    "logs",
    "local",
    "roaming",
];

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;

const FALLBACK_MAX_DEPTH: usize = 4;
const FALLBACK_MAX_ENTRIES: usize = 16_000;
const FALLBACK_BUDGET: Duration = Duration::from_millis(120);

const CONN_STR: &str = "Provider=Search.CollatorDSO;Extended Properties='Application=Windows';";

/// Reusable warm `ADODB.Connection` to `Search.CollatorDSO` with cached COM `DISPID`s.
/// Lives on a single worker thread (COM apartment affinity).
#[derive(Default)]
pub struct Session {
    conn: Option<IDispatch>,
    id_execute: i32,
    id_close: i32,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure_open(&mut self) -> Result<&IDispatch> {
        if self.conn.is_none() {
            unsafe {
                let clsid = CLSIDFromProgID(w!("ADODB.Connection"))?;
                let conn: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER)?;
                let id_open = disp_id(&conn, w!("Open"))?;
                self.id_execute = disp_id(&conn, w!("Execute"))?;
                self.id_close = disp_id(&conn, w!("Close"))?;
                disp_call_id(&conn, id_open, &mut [var_bstr(CONN_STR)])?;
                self.conn = Some(conn);
            }
        }
        Ok(self.conn.as_ref().unwrap())
    }

    fn reset(&mut self) {
        if let Some(conn) = self.conn.take() {
            unsafe {
                let _ = disp_call_id(&conn, self.id_close, &mut []);
            }
        }
    }

    /// Execute a `SYSTEMINDEX` query on the warm connection, reconnecting once if it went stale.
    fn query(&mut self, sql: &str, max: usize, content: bool) -> Result<Vec<Hit>> {
        let mut last_err = None;
        for _ in 0..2 {
            let conn = match self.ensure_open() {
                Ok(c) => c.clone(),
                Err(e) => {
                    last_err = Some(e);
                    self.reset();
                    continue;
                }
            };
            let id_exec = self.id_execute;
            match unsafe { run_sql(&conn, id_exec, sql, max, content) } {
                Ok(hits) => return Ok(hits),
                Err(e) => {
                    last_err = Some(e);
                    self.reset();
                }
            }
        }
        Err(last_err.unwrap_or_else(|| Error::from_hresult(windows::core::HRESULT(-1))))
    }

    /// Search file and folder names across the entire `SYSTEMINDEX` catalog on the warm connection.
    pub fn search(&mut self, query: &str, max: usize) -> Result<Vec<Hit>> {
        if max == 0 {
            return Ok(vec![]);
        }
        let Some(sql) = build_name_sql(query, max) else { return Ok(vec![]) };
        match self.query(&sql, max, false) {
            Ok(hits) => Ok(hits),
            Err(_) => search_winrt(query, max),
        }
    }

    /// Search indexed file contents/metadata via `FREETEXT(...)` on the warm connection.
    pub fn search_content(&mut self, query: &str, max: usize) -> Vec<Hit> {
        if max == 0 || query.trim().chars().count() < 3 {
            return vec![];
        }
        let Some(sql) = build_content_sql(query, max) else { return vec![] };
        self.query(&sql, max, true).unwrap_or_default()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.reset();
    }
}

/// One-shot convenience query (opens and closes a `Session`).
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    Session::new().search(query, max)
}

/// One-shot indexed content query.
pub fn search_content(query: &str, max: usize) -> Vec<Hit> {
    Session::new().search_content(query, max)
}

/// Search indexed files outside `%USERPROFILE%` (e.g. `C:\ProgramData`, secondary drives).
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    if max == 0 {
        return vec![];
    }
    let Some(home) = std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty()) else {
        return search(query, max).unwrap_or_default();
    };
    let Some(words_sql) = build_name_sql(query, max) else { return vec![] };
    let home_low = home.trim_end_matches('\\').to_ascii_lowercase();
    Session::new().query(&words_sql, max.saturating_mul(2), false).unwrap_or_default().into_iter().filter(|h| !h.path.to_ascii_lowercase().starts_with(&home_low)).take(max).collect()
}

/// Fast, bounded, cancellable breadth-first scan of the user's primary folders.
/// Avoids allocating full paths for non-matching entries so it scans thousands of files in a few ms.
pub fn scan_fallback(query: &str, max: usize, seen: &HashSet<String>, cancel: &dyn Fn() -> bool) -> Vec<Hit> {
    if max == 0 || query.trim().is_empty() || cancel() {
        return vec![];
    }
    let roots = fallback_roots();
    if roots.is_empty() {
        return vec![];
    }
    // Pre-fold query words once for fast substring pre-filtering before full fuzzy scoring.
    let raw_words: Vec<Vec<char>> = query.split_whitespace().map(|w| w.chars().map(smooth_core::search::fold).collect()).filter(|w: &Vec<char>| !w.is_empty()).collect();
    if raw_words.is_empty() {
        return vec![];
    }

    let deadline = Instant::now() + FALLBACK_BUDGET;
    let mut visited = 0usize;
    let mut local_seen = HashSet::new();
    let mut found: Vec<(i32, Hit)> = Vec::new();
    let mut queue: VecDeque<(PathBuf, usize)> = roots.iter().map(|p| (p.clone(), 0)).collect();
    let mut folded = Vec::with_capacity(64);

    while let Some((dir, depth)) = queue.pop_front() {
        if cancel() || visited >= FALLBACK_MAX_ENTRIES || Instant::now() >= deadline {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            visited += 1;
            if (visited & 127) == 0 && (cancel() || Instant::now() >= deadline) {
                break;
            }
            if visited >= FALLBACK_MAX_ENTRIES {
                break;
            }
            let Ok(ft) = entry.file_type() else { continue };
            let is_dir = ft.is_dir();
            let file_name = entry.file_name();
            let name = file_name.to_string_lossy();

            // Skip hidden/dot files & folders and everything inside them.
            if name.starts_with('.') || (is_dir && is_skipped_name(&name)) {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if is_hidden_attrs(meta_attrs(&meta)) {
                    continue;
                }
            }

            // Fast zero-allocation pre-check: check folded chars contain query words (or short fuzzy word).
            let mut matched_score = None;
            if quick_match(&name, &raw_words, &mut folded) || (raw_words.len() == 1 && raw_words[0].len() >= 2 && name.len() <= 64) {
                matched_score = smooth_core::search::score(query, &name);
            }

            if let Some(s) = matched_score {
                let path = entry.path();
                let path_str = path.to_string_lossy().into_owned();
                if !is_noisy_path(&path_str) {
                    let key = path_str.to_ascii_lowercase();
                    if !seen.contains(&key) && local_seen.insert(key) {
                        found.push((s, Hit { name: name.into_owned(), path: path_str, folder: is_dir, content: false }));
                    }
                }
                if is_dir && depth < FALLBACK_MAX_DEPTH && !ft.is_symlink() {
                    queue.push_back((path, depth + 1));
                }
            } else if is_dir && depth < FALLBACK_MAX_DEPTH && !ft.is_symlink() {
                queue.push_back((entry.path(), depth + 1));
            }
        }
    }

    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.len().cmp(&b.1.name.len())));
    found.into_iter().take(max).map(|(_, h)| h).collect()
}

fn quick_match(name: &str, words: &[Vec<char>], buf: &mut Vec<char>) -> bool {
    buf.clear();
    buf.extend(name.chars().map(smooth_core::search::fold));
    words.iter().all(|w| buf.windows(w.len()).any(|win| win == w.as_slice()))
}

fn is_skipped_name(name: &str) -> bool {
    SKIP_DIRS.iter().any(|d| name.eq_ignore_ascii_case(d))
}

/// Escape a token for safe inclusion inside a single-quoted Windows Search SQL `LIKE` pattern.
fn escape_like(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    for c in word.chars() {
        if c.is_control() {
            continue;
        }
        match c {
            '\'' => out.push_str("''"),
            '[' | ']' | '%' | '_' => {
                out.push('[');
                out.push(c);
                out.push(']');
            }
            _ => out.push(c),
        }
    }
    out
}

/// Escape a phrase for safe inclusion inside a single-quoted Windows Search SQL string literal.
fn escape_sql_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_control() {
            continue;
        }
        if c == '\'' {
            out.push_str("''");
        } else {
            out.push(c);
        }
    }
    out
}

/// Build a relevance-ordered `SYSTEMINDEX` SQL query matching every word in `System.FileName`.
pub fn build_name_sql(query: &str, max: usize) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(escape_like).filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return None;
    }
    // Over-fetch so noise filtering (AppData, Start Menu, desktop.ini) still fills `max`.
    let limit = (max.saturating_mul(3)).clamp(16, 64);
    let clauses = words.iter().map(|w| format!("System.FileName LIKE '%{w}%'")).collect::<Vec<_>>().join(" AND ");
    Some(format!(
        "SELECT TOP {limit} System.ItemName, System.ItemPathDisplay, System.ItemType FROM SYSTEMINDEX WHERE SCOPE='file:' AND {clauses} ORDER BY System.Search.Rank DESC, System.DateModified DESC"
    ))
}

/// Build a relevance-ordered `SYSTEMINDEX` SQL query matching indexed file contents/metadata.
pub fn build_content_sql(query: &str, max: usize) -> Option<String> {
    let phrase = escape_sql_literal(query.trim());
    if phrase.is_empty() {
        return None;
    }
    let limit = (max.saturating_mul(3)).clamp(12, 48);
    Some(format!(
        "SELECT TOP {limit} System.ItemName, System.ItemPathDisplay, System.ItemType FROM SYSTEMINDEX WHERE SCOPE='file:' AND FREETEXT('{phrase}') ORDER BY System.Search.Rank DESC, System.DateModified DESC"
    ))
}

fn is_hidden_attrs(attrs: u32) -> bool {
    attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
}

fn meta_attrs(meta: &std::fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes()
}

fn has_dot_segment(path: &str) -> bool {
    path.split(['\\', '/']).any(|seg| seg.starts_with('.') && seg != "." && seg != "..")
}

fn of_use(path: &str) -> bool {
    !path.is_empty() && !is_noisy_path(path)
}
/// What was typed, without the signs that mean something in a question.
fn words(query: &str) -> impl Iterator<Item = String> + '_ {
    query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':', '\0'], "")).filter(|w| !w.is_empty())
}
fn is_noisy_path(path: &str) -> bool {
    let low = path.to_ascii_lowercase();
    has_dot_segment(path) || OF_NO_USE.iter().any(|p| low.contains(p))
}

fn is_hidden_on_disk(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| is_hidden_attrs(meta_attrs(&m)))
}

fn fallback_roots() -> &'static [PathBuf] {
    static PATHS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    PATHS.get_or_init(|| {
        let Some(home) = std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty()) else {
            return vec![];
        };
        let home = PathBuf::from(home);
        let mut roots = Vec::new();
        for sub in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos", "OneDrive"] {
            let p = home.join(sub);
            if p.is_dir() && !is_hidden_on_disk(&p.to_string_lossy()) {
                roots.push(p);
            }
        }
        if let Ok(entries) = std::fs::read_dir(&home) {
            for e in entries.flatten() {
                let p = e.path();
                let name = e.file_name();
                let s = name.to_string_lossy();
                if p.is_dir() && !s.starts_with('.') && !is_skipped_name(&s) && !roots.contains(&p) && !e.metadata().is_ok_and(|m| is_hidden_attrs(meta_attrs(&m))) {
                    roots.push(p);
                }
            }
        }
        roots
    })
}

// -----------------------------------------------------------------------------
// Native Windows Search Index (`ADODB.Connection` -> `Search.CollatorDSO`)
// -----------------------------------------------------------------------------

unsafe fn run_sql(conn: &IDispatch, id_exec: i32, sql: &str, max: usize, content: bool) -> Result<Vec<Hit>> {
    let rs_var = disp_call_id(conn, id_exec, &mut [var_bstr(sql)])?;
    let rs = var_dispatch(&rs_var);
    clear_var(rs_var);
    let Some(rs) = rs else { return Ok(vec![]) };

    // Resolve Recordset & Fields DISPIDs once per query rather than per row.
    let id_eof = disp_id(&rs, w!("EOF"))?;
    let id_fields = disp_id(&rs, w!("Fields"))?;
    let id_move_next = disp_id(&rs, w!("MoveNext"))?;
    let id_rs_close = disp_id(&rs, w!("Close"))?;

    let mut id_item: Option<i32> = None;
    let mut id_value: Option<i32> = None;
    let mut hits = Vec::with_capacity(max);
    let mut seen = HashSet::new();

    while hits.len() < max && !var_bool(&disp_get_id(&rs, id_eof).unwrap_or_default()) {
        if let Ok(fields_var) = disp_get_id(&rs, id_fields) {
            if let Some(fields) = var_dispatch(&fields_var) {
                let item_id = match id_item {
                    Some(id) => id,
                    None => {
                        let id = disp_id(&fields, w!("Item"))?;
                        id_item = Some(id);
                        id
                    }
                };
                let name = field_string(&fields, item_id, &mut id_value, 0);
                let path = field_string(&fields, item_id, &mut id_value, 1);
                let item_type = field_string(&fields, item_id, &mut id_value, 2);
                if !path.is_empty() && !name.is_empty() && !is_noisy_path(&path) && !is_hidden_on_disk(&path) {
                    let key = path.to_ascii_lowercase();
                    if seen.insert(key) {
                        let folder = item_type.eq_ignore_ascii_case("Directory") || (item_type.is_empty() && Path::new(&path).is_dir());
                        hits.push(Hit { name, path, folder, content });
                    }
                }
            }
            clear_var(fields_var);
        }
        if disp_call_id(&rs, id_move_next, &mut []).is_err() {
            break;
        }
    }
    let _ = disp_call_id(&rs, id_rs_close, &mut []);
    Ok(hits)
}

unsafe fn disp_id(disp: &IDispatch, name: PCWSTR) -> Result<i32> {
    let mut id = 0i32;
    disp.GetIDsOfNames(&GUID::zeroed(), &name, 1, 0, &mut id)?;
    Ok(id)
}

unsafe fn disp_call_id(disp: &IDispatch, id: i32, args: &mut [VARIANT]) -> Result<VARIANT> {
    args.reverse();
    let params = DISPPARAMS { rgvarg: if args.is_empty() { std::ptr::null_mut() } else { args.as_mut_ptr() }, rgdispidNamedArgs: std::ptr::null_mut(), cArgs: args.len() as u32, cNamedArgs: 0 };
    let mut result = VARIANT::default();
    let r = disp.Invoke(id, &GUID::zeroed(), 0, DISPATCH_METHOD, &params, Some(&mut result), None, None);
    for a in args {
        let _ = VariantClear(a);
    }
    r?;
    Ok(result)
}

unsafe fn disp_get_id(disp: &IDispatch, id: i32) -> Result<VARIANT> {
    let params = DISPPARAMS::default();
    let mut result = VARIANT::default();
    disp.Invoke(id, &GUID::zeroed(), 0, DISPATCH_PROPERTYGET, &params, Some(&mut result), None, None)?;
    Ok(result)
}

unsafe fn disp_call_get_id(disp: &IDispatch, id: i32, args: &mut [VARIANT]) -> Result<VARIANT> {
    args.reverse();
    let params = DISPPARAMS { rgvarg: if args.is_empty() { std::ptr::null_mut() } else { args.as_mut_ptr() }, rgdispidNamedArgs: std::ptr::null_mut(), cArgs: args.len() as u32, cNamedArgs: 0 };
    let mut result = VARIANT::default();
    let r = disp.Invoke(id, &GUID::zeroed(), 0, DISPATCH_METHOD | DISPATCH_PROPERTYGET, &params, Some(&mut result), None, None);
    for a in args {
        let _ = VariantClear(a);
    }
    r?;
    Ok(result)
}

unsafe fn field_string(fields: &IDispatch, id_item: i32, id_value: &mut Option<i32>, idx: i32) -> String {
    let Ok(item_var) = disp_call_get_id(fields, id_item, &mut [VARIANT::from(idx)]) else {
        return String::new();
    };
    let out = var_dispatch(&item_var)
        .and_then(|field| {
            let vid = match *id_value {
                Some(id) => id,
                None => {
                    let id = disp_id(&field, w!("Value")).ok()?;
                    *id_value = Some(id);
                    id
                }
            };
            disp_get_id(&field, vid).ok()
        })
        .map(|v| {
            let s = var_to_string(&v);
            clear_var(v);
            s
        })
        .unwrap_or_default();
    clear_var(item_var);
    out
}

fn var_bstr(s: &str) -> VARIANT {
    VARIANT::from(BSTR::from(s))
}

unsafe fn clear_var(mut v: VARIANT) {
    let _ = VariantClear(&mut v);
}

unsafe fn var_dispatch(v: &VARIANT) -> Option<IDispatch> {
    IDispatch::try_from(v).ok()
}

unsafe fn var_bool(v: &VARIANT) -> bool {
    bool::try_from(v).unwrap_or(false)
}

unsafe fn var_to_string(v: &VARIANT) -> String {
    let vt = v.Anonymous.Anonymous.vt;
    if vt == VT_EMPTY {
        return String::new();
    }
    if vt == VT_BSTR {
        return BSTR::try_from(v).map(|b| b.to_string()).unwrap_or_default();
    }
    if vt == VT_I4 {
        return i32::try_from(v).map(|n| n.to_string()).unwrap_or_default();
    }
    if vt == VT_UI4 {
        return u32::try_from(v).map(|n| n.to_string()).unwrap_or_default();
    }
    if vt == VT_I2 {
        return i16::try_from(v).map(|n| n.to_string()).unwrap_or_default();
    }
    BSTR::try_from(v).map(|b| b.to_string()).unwrap_or_default()
}

// -----------------------------------------------------------------------------
// WinRT `Storage::Search` fallback (if `ADODB.Connection` is unavailable)
// -----------------------------------------------------------------------------

fn search_winrt(query: &str, max: usize) -> Result<Vec<Hit>> {
    let home = std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty());
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    let (Some(home), false) = (home, words.is_empty()) else { return Ok(vec![]) };
    let filter = words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND ");
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(home))?.join()?;
    // More than needed, as the folders of programs can fill the first ones.
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, 4 * max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false), content: false }))
        .filter(|h| !h.path.is_empty() && !is_noisy_path(&h.path))
        .take(max)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watches_a_folder_until_nobody_wants_to_know() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        let dir = std::env::temp_dir().join(format!("smooth-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = channel();
        let watch = super::watch(&dir, move || tx.send(()).unwrap_or_default());
        // It takes a moment until somebody looks.
        let heard = (0..100).any(|i| {
            std::fs::write(dir.join("a.json"), i.to_string()).unwrap();
            rx.recv_timeout(std::time::Duration::from_millis(100)).is_ok()
        });
        assert!(heard);
        drop(watch);
        // The thread has gone, and what it had to tell with it.
        let end = std::iter::repeat_with(|| rx.recv_timeout(std::time::Duration::from_secs(20))).find_map(|r| r.err());
        assert_eq!(end, Some(RecvTimeoutError::Disconnected));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn sql_builders_escape_quotes_and_wildcards() {
        let sql = build_name_sql("o'reilly 100%_test [v2]", 8).unwrap();
        assert!(sql.contains("SELECT TOP 24"));
        assert!(sql.contains("SYSTEMINDEX"));
        assert!(sql.contains("System.FileName LIKE '%o''reilly%'"));
        assert!(sql.contains("System.FileName LIKE '%100[%][_]test%'"));
        assert!(sql.contains("System.FileName LIKE '%[[]v2[]]%'"));
        assert!(sql.contains("ORDER BY System.Search.Rank DESC, System.DateModified DESC"));

        let content = build_content_sql("it's working\0", 5).unwrap();
        assert!(content.contains("FREETEXT('it''s working')"));
        assert!(build_name_sql("   ", 8).is_none());
        assert!(build_content_sql("", 8).is_none());
    }

    #[test]
    fn noise_and_skip_filters_work() {
        assert!(is_noisy_path(r"C:\Users\me\AppData\Local\Temp\foo.txt"));
        assert!(is_noisy_path(r"C:\Users\me\AppData\Local\Packages\x\foo.txt"));
        assert!(is_noisy_path(r"C:\Users\me\AppData\Roaming\.minecraft"));
        assert!(is_noisy_path(r"C:\Users\me\AppData\Roaming\.minecraft\mods"));
        assert!(is_noisy_path(r"C:\Users\me\Desktop\.hidden\secret.txt"));
        assert!(is_noisy_path(r"C:\ProgramData\Microsoft\Windows\Start Menu\foo.lnk"));
        assert!(is_noisy_path(r"C:\$Recycle.Bin\S-1-5\item"));
        assert!(is_noisy_path(r"C:\Users\me\Desktop\desktop.ini"));
        assert!(is_noisy_path(r"D:\app\node_modules\.bin\tsc.cmd") && is_noisy_path(r"C:\py\__pycache__\a.pyc"));
        assert!(!is_noisy_path(r"C:\Users\me\Documents\notes.txt"));
        assert!(is_hidden_attrs(FILE_ATTRIBUTE_HIDDEN));
        assert!(is_hidden_attrs(FILE_ATTRIBUTE_SYSTEM));
        assert!(!is_hidden_attrs(0x20));
        assert!(is_skipped_name("node_modules"));
        assert!(is_skipped_name("NODE_MODULES"));
        assert!(is_skipped_name("appdata"));
        assert!(is_skipped_name("target"));
        assert!(!is_skipped_name("documents"));
    }

    #[test]
    fn fallback_scan_respects_cancel_and_quick_match() {
        let mut buf = Vec::new();
        let words = vec!["smooth".chars().collect(), "note".chars().collect()];
        assert!(quick_match("Smooth_Note_2026.txt", &words, &mut buf));
        assert!(!quick_match("other.txt", &words, &mut buf));
        assert!(scan_fallback("smooth_test_note", 8, &HashSet::new(), &|| true).is_empty());
    }

    #[test]
    #[ignore = "benchmarks live warm SYSTEMINDEX queries and fallback scan on this machine"]
    fn live_systemindex_query_returns_results() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let mut s = Session::new();
        let t0 = Instant::now();
        let hits = s.search("config", 8).expect("SYSTEMINDEX query should succeed");
        let cold = t0.elapsed();
        assert!(!hits.is_empty());

        let t1 = Instant::now();
        for q in ["config", "desktop", "driver", "network", "security"] {
            let _ = s.search(q, 8).unwrap();
        }
        let warm_avg = t1.elapsed() / 5;

        let t2 = Instant::now();
        let fb = scan_fallback(".minecraft", 8, &HashSet::new(), &|| false);
        let fb_time = t2.elapsed();
        assert!(fb.is_empty(), "hidden dot-folder .minecraft must not appear: {fb:?}");

        eprintln!("cold={cold:?}, warm_avg={warm_avg:?}, fallback(.minecraft)={} hits in {fb_time:?}", fb.len());
    }
}
