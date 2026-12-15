//! 仓库扫描与体检。全部通过 git CLI 取证，保证"我们看到的"和"git 实际用的"是同一个东西。

use crate::model::*;
use crate::platform;
use crate::resolver::{canonicalize_best_effort, expand_home, url_protocol, Resolver};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

static GIT_VERSION: OnceLock<String> = OnceLock::new();
static ID_SEQ: AtomicU64 = AtomicU64::new(1);

/// 路径归一：统一斜杠并去掉尾部斜杠（保留盘符根如 `C:/`），作为 repo_tags / ignored_repos 的 key
pub fn norm_path(p: &str) -> String {
    let clean = platform::clean_path_str(p.trim());
    let trimmed = clean.trim_end_matches('/');
    if trimmed.is_empty() && clean.starts_with('/') {
        return "/".into();
    }
    platform::fix_drive_root(trimmed)
}

pub fn next_seq() -> u64 {
    ID_SEQ.fetch_add(1, Ordering::Relaxed)
}

pub fn next_id(prefix: &str) -> String {
    format!("{}_{}_{}", prefix, now_ms(), next_seq())
}

pub fn git_version() -> String {
    GIT_VERSION
        .get_or_init(|| {
            platform::silent_command("git")
                .arg("--version")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_else(|| "unknown".into())
        })
        .clone()
}

/// includeIf "hasconfig:remote.*.url" 需要 git >= 2.36
pub fn hasconfig_supported() -> bool {
    let v = git_version();
    let nums: Vec<u32> = v
        .split_whitespace()
        .find(|t| t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
        .unwrap_or("0")
        .split('.')
        .take(2)
        .filter_map(|x| x.parse().ok())
        .collect();
    match nums.as_slice() {
        [maj, min, ..] => *maj > 2 || (*maj == 2 && *min >= 36),
        [maj] => *maj > 2,
        _ => false,
    }
}

fn skip_dir(name: &str) -> bool {
    const SKIP: &[&str] = &[
        "node_modules",
        "target",
        "dist",
        "build",
        "vendor",
        "Pods",
        ".venv",
        "venv",
        "__pycache__",
        "Library",
        ".Trash",
        ".cache",
        ".npm",
        ".cargo",
        ".rustup",
        ".nvm",
        ".pyenv",
        ".local",
        "Applications",
        "Music",
        "Movies",
        "Videos",
        "Pictures",
        // Windows 常见系统与大体积目录
        "AppData",
        "$RECYCLE.BIN",
        "System Volume Information",
        "Windows",
        "Program Files",
        "Program Files (x86)",
        "ProgramData",
        "Contacts",
        "Searches",
        "Saved Games",
        "Links",
        "Favorites",
        "PerfLogs",
        "MSOCache",
        "Recovery",
    ];
    #[cfg(windows)]
    {
        SKIP.iter().any(|s| s.eq_ignore_ascii_case(name))
    }
    #[cfg(not(windows))]
    {
        SKIP.contains(&name)
    }
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>, cap: usize) {
    if depth == 0 || out.len() >= cap {
        return;
    }
    if dir.join(".git").exists() {
        out.push(dir.to_path_buf());
        return; // 不再往里找嵌套仓库
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut subdirs: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            !skip_dir(name) && !name.starts_with('.')
        })
        .collect();
    subdirs.sort();
    for d in subdirs {
        walk(&d, depth - 1, out, cap);
    }
}

fn git_out(repo: &Path, args: &[&str]) -> Option<String> {
    let out = platform::silent_command("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// 返回 (value, origin_file, scope)
fn effective_config_item(repo: &Path, key: &str) -> (Option<String>, Option<String>, Option<String>) {
    let out = platform::silent_command("git")
        .arg("-C")
        .arg(repo)
        .args(["config", "--show-scope", "--show-origin", "--get", key])
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            let line = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let parts: Vec<&str> = line.split('\t').collect();
            let strip_file = |s: &str| {
                let t = s.trim();
                t.strip_prefix("file:").unwrap_or(t).to_string()
            };
            if parts.len() >= 3 {
                return (
                    Some(parts[2].trim().to_string()),
                    Some(strip_file(parts[1])),
                    Some(parts[0].trim().to_string()),
                );
            }
            if parts.len() == 2 {
                return (
                    Some(parts[1].trim().to_string()),
                    Some(strip_file(parts[0])),
                    None,
                );
            }
            if !line.is_empty() {
                return (Some(line), None, None);
            }
        }
    }
    (None, None, None)
}

/// 返回 (email, 来源文件)（向后兼容接口）
pub fn effective_email(repo: &Path) -> (Option<String>, Option<String>) {
    let (val, origin, _) = effective_config_item(repo, "user.email");
    (val, origin)
}

/// 读取仓库本地 `.git/config` 中硬写的 (user.name, user.email)
pub fn local_identity(repo: &Path) -> (Option<String>, Option<String>) {
    let name = git_out(repo, &["config", "--local", "--get", "user.name"]);
    let email = git_out(repo, &["config", "--local", "--get", "user.email"]);
    (name, email)
}

/// 清除仓库本地 `.git/config` 里的 user.name / user.email，让全局 includeIf 规则接管
pub fn clear_local_identity(repo: &Path) -> Result<usize, String> {
    if !repo.is_dir() || !repo.join(".git").exists() {
        return Err("不是有效的 Git 仓库目录".into());
    }
    let mut cleared = 0;
    for key in ["user.email", "user.name"] {
        let out = platform::silent_command("git")
            .arg("-C")
            .arg(repo)
            .args(["config", "--local", "--unset-all", key])
            .output()
            .map_err(|e| format!("执行 git 失败: {}", e))?;
        if out.status.success() {
            cleared += 1;
        } else if out.status.code() != Some(5) {
            // exit code 5 表示该 key 本来就不存在，不算错
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!("清除本地 {} 失败: {}", key, err));
        }
    }
    Ok(cleared)
}

/// 读取仓库 remote URL：优先 `origin`，若无 `origin` 则取第一个已配置的 remote
pub fn remote_of(repo: &Path) -> Option<String> {
    if let Some(origin) = git_out(repo, &["config", "--get", "remote.origin.url"]) {
        return Some(origin);
    }
    let all = git_out(repo, &["config", "--get-regexp", r"^remote\..*\.url$"])?;
    all.lines()
        .next()
        .and_then(|line| line.split_once(' ').map(|(_, u)| u.trim().to_string()))
        .filter(|u| !u.is_empty())
}

fn auth_summary(res: &Resolution) -> Option<String> {
    if let (Some(u), Some(kind)) = (&res.http_username, res.auth_kind) {
        return Some(format!("{} · {}", kind.label(), u));
    }
    if let Some(key) = &res.ssh_key {
        let short = Path::new(key)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(key);
        return Some(format!("SSH · {}", short));
    }
    None
}

pub fn repo_entry(store: &Store, repo: &Path) -> RepoEntry {
    let remote = remote_of(repo);
    let remote_protocol = remote.as_deref().and_then(url_protocol).map(String::from);
    let (email, source, scope) = effective_config_item(repo, "user.email");
    let (name, _, name_scope) = effective_config_item(repo, "user.name");
    let has_local_override =
        scope.as_deref() == Some("local") || name_scope.as_deref() == Some("local");

    let path = repo.display().to_string();
    let (res, status) =
        Resolver::judge_full(store, &path, remote.as_deref(), email.as_deref(), name.as_deref());
    let norm = norm_path(&path);
    let tag_id = store
        .repo_tags
        .get(&norm)
        .or_else(|| {
            store
                .repo_tags
                .iter()
                .find(|(k, _)| platform::path_eq(&norm_path(k), &norm))
                .map(|(_, v)| v)
        })
        .cloned();

    RepoEntry {
        path,
        remote,
        remote_protocol,
        current_name: name,
        current_email: email,
        current_source: source,
        current_scope: scope,
        has_local_override,
        expected_profile_id: res.profile_id.clone(),
        expected_label: res.profile_label.clone(),
        expected_name: res.user_name.clone(),
        expected_email: res.user_email.clone(),
        expected_auth_summary: auth_summary(&res),
        winner_rule_id: res.winner_rule_id.clone(),
        auth_warning: res.protocol_mismatch,
        status,
        tag_id,
        fixed: false,
    }
}

pub fn scan(store: &Store) -> Vec<RepoEntry> {
    let mut repos: Vec<PathBuf> = vec![];
    for root in &store.settings.scan_roots {
        let p = PathBuf::from(expand_home(root));
        if p.is_dir() {
            walk(&p, 5, &mut repos, 1000);
        }
    }
    repos.sort();
    repos.dedup();
    let ignored: Vec<String> = store
        .ignored_repos
        .iter()
        .map(|p| norm_path(&expand_home(p)))
        .collect();
    let active: Vec<PathBuf> = repos
        .into_iter()
        .filter(|r| {
            let key = norm_path(&r.display().to_string());
            !ignored.iter().any(|ig| platform::path_eq(ig, &key))
        })
        .collect();

    if active.len() <= 4 {
        return active.iter().map(|r| repo_entry(store, r)).collect();
    }

    // 多线程并行扫描（最多 8 线程），显著缩短多仓库 git 子进程耗时
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 8))
        .unwrap_or(4);
    let indexed: Vec<(usize, PathBuf)> = active.into_iter().enumerate().collect();
    let queue = Mutex::new(indexed.into_iter());
    let results: Mutex<Vec<(usize, RepoEntry)>> = Mutex::new(Vec::new());

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let next = {
                    let mut q = queue.lock().unwrap();
                    q.next()
                };
                let Some((idx, repo)) = next else { break };
                let entry = repo_entry(store, &repo);
                results.lock().unwrap().push((idx, entry));
            });
        }
    });

    let mut out = results.into_inner().unwrap();
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, e)| e).collect()
}

/// 单仓库绑定：置顶一条 RepoPin 规则（已存在则更新并移回索引 0，避免被上方规则压住）
pub fn pin(store: &mut Store, path: &str, profile_id: &str) -> Rule {
    let abs = norm_path(&expand_home(path));
    let abs_canon = norm_path(&canonicalize_best_effort(&abs));

    let existing_pos = store.rules.iter().position(|r| {
        if r.kind != RuleKind::RepoPin {
            return false;
        }
        let rp = norm_path(&expand_home(&r.pattern));
        let rp_canon = norm_path(&canonicalize_best_effort(&rp));
        platform::path_eq(&rp, &abs) || platform::path_eq(&rp_canon, &abs_canon)
    });

    if let Some(pos) = existing_pos {
        let mut rule = store.rules.remove(pos);
        rule.profile_id = profile_id.to_string();
        rule.pattern = abs;
        rule.enabled = true;
        store.rules.insert(0, rule.clone());
        return rule;
    }

    let rule = Rule {
        id: next_id("r"),
        profile_id: profile_id.to_string(),
        kind: RuleKind::RepoPin,
        pattern: abs,
        enabled: true,
    };
    store.rules.insert(0, rule.clone());
    rule
}

pub fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
