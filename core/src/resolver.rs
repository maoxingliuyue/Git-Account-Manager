//! 解析器：输入一个路径或 remote URL，输出**最终生效的身份 + 来源链 + 凭据 + 每条规则的命中情况**。
//!
//! 规则：`store.rules` 的索引顺序即优先级，**索引 0 最高，首个命中者胜出**。
//! 生成配置时按逆序写入 includeIf（git 是后者覆盖前者），两边语义严格对齐。

use crate::model::*;
use crate::platform;
use std::path::{Path, PathBuf};

pub fn is_url(s: &str) -> bool {
    let s = s.trim();
    if s.contains("://") {
        return true;
    }
    // scp-like: [user@]host:path（冒号后不是本地路径分隔符，且不是 Windows 盘符）
    if let Some(idx) = s.find(':') {
        if idx > 1 {
            let left = &s[..idx];
            let rest = &s[idx + 1..];
            let host = left.rsplit('@').next().unwrap_or(left);
            return !rest.starts_with('/')
                && !rest.starts_with('\\')
                && !left.contains('/')
                && !left.contains('\\')
                && host.contains('.');
        }
    }
    false
}

pub fn expand_home(p: &str) -> String {
    let p = p.trim();
    let home = platform::home_dir_env();
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        if let Some(h) = home {
            let h_clean = platform::clean_path_str(&h);
            let rest_clean = platform::clean_path_str(rest);
            return format!("{}/{}", h_clean.trim_end_matches('/'), rest_clean);
        }
    }
    if p == "~" {
        if let Some(h) = home {
            return platform::clean_path_str(&h);
        }
    }
    platform::clean_path_str(p)
}

pub fn ensure_slash(p: &str) -> String {
    let clean = platform::clean_path_str(p);
    if clean.ends_with('/') {
        clean
    } else {
        format!("{}/", clean)
    }
}

/// 沿祖先解析符号链接（与 git 评估 `gitdir:` 时的真实路径保持一致）：
/// - 如果路径本身存在，直接 canonicalize；
/// - 如果路径尚未创建（如预演假设路径），找到最深的已存在祖先 canonicalize 后拼回剩余后缀；
/// - Windows 下自动剥离 `\\?\` 扩展前缀并统一为正斜杠 `/`。
pub fn canonicalize_best_effort(p: &str) -> String {
    let expanded = expand_home(p);
    let trimmed = expanded.trim_end_matches('/');
    if trimmed.is_empty() {
        return expanded;
    }
    let check_str = platform::fix_drive_root(trimmed);

    // Windows 下遇到不存在的 Unix 风格路径（如跨平台单测中的 /Users/...），不要把 '/' 误解析成当前盘符根
    #[cfg(windows)]
    if check_str.starts_with('/') && !check_str.starts_with("//") && !Path::new(&check_str).exists() {
        return check_str;
    }

    let path = Path::new(&check_str);
    if let Ok(c) = std::fs::canonicalize(path) {
        return platform::clean_path(&c);
    }
    let mut cur = path;
    let mut suffix: Vec<&std::ffi::OsStr> = Vec::new();
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            suffix.push(name);
        }
        if parent.exists() {
            if let Ok(mut base) = std::fs::canonicalize(parent) {
                for seg in suffix.into_iter().rev() {
                    base.push(seg);
                }
                return platform::clean_path(&base);
            }
            break;
        }
        if parent == cur {
            break;
        }
        cur = parent;
    }
    check_str
}

pub fn normalize_path(p: &str) -> String {
    ensure_slash(&canonicalize_best_effort(p))
}

/// 判断 remote URL 的协议："ssh" | "https" | "http"
pub fn url_protocol(u: &str) -> Option<&'static str> {
    let u = u.trim();
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("https://") {
        return Some("https");
    }
    if lower.starts_with("http://") {
        return Some("http");
    }
    if lower.starts_with("ssh://") || is_url(u) {
        return Some("ssh");
    }
    None
}

/// 从 remote URL 提取 authority（可能含 `:port`，如 `bitbucket.company.com:7990`）
pub fn url_host_with_port(u: &str) -> Option<String> {
    let u = u.trim();
    if let Some(i) = u.find("://") {
        let after = &u[i + 3..];
        let auth = after.split('/').next().unwrap_or("");
        let host_port = auth.rsplit('@').next().unwrap_or(auth);
        if !host_port.is_empty() {
            return Some(host_port.to_string());
        }
        return None;
    }
    // scp-like: [user@]host:path
    if let Some(i) = u.find(':') {
        if i > 1 {
            let left = &u[..i];
            let host = left.rsplit('@').next().unwrap_or(left);
            if !host.is_empty() && !host.contains('/') {
                return Some(host.to_string());
            }
        }
    }
    None
}

/// 从 remote URL 提取纯 host（不含端口）：`ssh://git@github.com:22/a/b.git` → `github.com`
pub fn url_host(u: &str) -> Option<String> {
    let hp = url_host_with_port(u)?;
    if let Some((h, port)) = hp.rsplit_once(':') {
        if port.parse::<u16>().is_ok() {
            return Some(h.to_string());
        }
    }
    Some(hp)
}

pub fn glob_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    m(&p, &t)
}

fn m(p: &[char], t: &[char]) -> bool {
    if p.is_empty() {
        return t.is_empty();
    }
    if p[0] == '*' {
        if p.len() > 1 && p[1] == '*' {
            for i in 0..=t.len() {
                if m(&p[2..], &t[i..]) {
                    return true;
                }
            }
            return false;
        }
        for i in 0..=t.len() {
            if i > 0 && t[i - 1] == '/' {
                break;
            }
            if m(&p[1..], &t[i..]) {
                return true;
            }
        }
        return false;
    }
    if t.is_empty() {
        return false;
    }
    if p[0] == '?' || p[0] == t[0] {
        return m(&p[1..], &t[1..]);
    }
    false
}

/// 判断给定凭据列表如何响应指定 remote（协议 + 主机）
fn select_credential<'a>(
    profile: &'a Profile,
    remote_url: Option<&str>,
) -> (Option<&'a Credential>, Option<String>) {
    let Some(r) = remote_url.filter(|s| !s.trim().is_empty() && *s != "—") else {
        // 无 remote 时，优先展示第一条有效凭据
        let first = profile
            .credentials
            .iter()
            .find(|c| {
                (c.is_ssh() && !c.key_path.trim().is_empty())
                    || (c.is_http() && !c.username.trim().is_empty())
            })
            .or_else(|| profile.credentials.first());
        return (first, None);
    };

    let proto = url_protocol(r);
    let host_port = url_host_with_port(r).map(|s| s.to_ascii_lowercase());
    let host_only = url_host(r).map(|s| s.to_ascii_lowercase());

    match proto {
        Some("https") | Some("http") => {
            let target_auth = if proto == Some("https") {
                AuthKind::Https
            } else {
                AuthKind::Http
            };
            let hit = profile
                .credentials
                .iter()
                .find(|c| {
                    c.auth == target_auth
                        && !c.username.trim().is_empty()
                        && host_port.as_deref() == Some(c.clean_host().to_ascii_lowercase().as_str())
                })
                .or_else(|| {
                    profile.credentials.iter().find(|c| {
                        c.is_http()
                            && !c.username.trim().is_empty()
                            && host_only.as_deref()
                                == Some(c.ssh_hostname().to_ascii_lowercase().as_str())
                    })
                });
            if hit.is_some() {
                return (hit, None);
            }
            // 未找到 HTTP/HTTPS 凭据：检查是否误配了同主机的 SSH 凭据
            let has_ssh_same_host = profile.credentials.iter().any(|c| {
                c.is_ssh()
                    && !c.key_path.trim().is_empty()
                    && host_only.as_deref()
                        == Some(c.ssh_hostname().to_ascii_lowercase().as_str())
            });
            let warn = if has_ssh_same_host {
                Some(format!(
                    "仓库使用 {} 远程地址，但该身份只为 {} 配置了 SSH Key（SSH Key 不会对 {} 生效）",
                    proto.unwrap().to_uppercase(),
                    host_only.as_deref().unwrap_or("此主机"),
                    proto.unwrap().to_uppercase()
                ))
            } else if !profile.credentials.is_empty() {
                Some(format!(
                    "该身份尚未为 {}://{} 配置账号凭据，推拉时将退回系统默认凭据",
                    proto.unwrap(),
                    host_port.as_deref().unwrap_or("")
                ))
            } else {
                None
            };
            (None, warn)
        }
        Some("ssh") => {
            let hit = profile.credentials.iter().find(|c| {
                c.is_ssh()
                    && !c.key_path.trim().is_empty()
                    && (host_only.as_deref()
                        == Some(c.ssh_hostname().to_ascii_lowercase().as_str())
                        || (!c.alias.trim().is_empty()
                            && host_only.as_deref()
                                == Some(c.alias.trim().to_ascii_lowercase().as_str())))
            });
            if hit.is_some() {
                return (hit, None);
            }
            let has_http_same_host = profile.credentials.iter().any(|c| {
                c.is_http()
                    && !c.username.trim().is_empty()
                    && host_only.as_deref()
                        == Some(c.ssh_hostname().to_ascii_lowercase().as_str())
            });
            let warn = if has_http_same_host {
                Some(format!(
                    "仓库使用 SSH 远程地址，但该身份只为 {} 配置了 HTTP/HTTPS 账号（不会生效于 SSH）",
                    host_only.as_deref().unwrap_or("此主机")
                ))
            } else if !profile.credentials.is_empty() {
                Some(format!(
                    "该身份尚未为 {} 配置 SSH Key，推拉时将走 ~/.ssh/config 默认设置",
                    host_only.as_deref().unwrap_or("")
                ))
            } else {
                None
            };
            (None, warn)
        }
        _ => (profile.credentials.first(), None),
    }
}

pub struct Resolver;

impl Resolver {
    pub fn resolve(store: &Store, input: &str) -> Resolution {
        Self::resolve_with_remote(store, input, None)
    }

    /// 如果输入是本机已存在的 Git 仓库目录，自动读取其 remote 与本地 `.git/config` 覆盖，再解析
    pub fn resolve_inspect(store: &Store, input: &str) -> Resolution {
        let trimmed = input.trim();
        if is_url(trimmed) {
            return Self::resolve_with_remote(store, trimmed, None);
        }
        let path = PathBuf::from(expand_home(trimmed));
        if path.is_dir() && path.join(".git").exists() {
            let remote = crate::scan::remote_of(&path);
            let mut res = Self::resolve_with_remote(store, trimmed, remote.as_deref());
            let (loc_name, loc_email) = crate::scan::local_identity(&path);
            res.local_override_name = loc_name;
            res.local_override_email = loc_email;
            if let Some(ref le) = res.local_override_email {
                res.source_chain.insert(
                    0,
                    format!(
                        "⚠ 本地覆盖：.git/config 钉死了 user.email = {}（优先级高于全局规则）",
                        le
                    ),
                );
            }
            return res;
        }
        Self::resolve_with_remote(store, trimmed, None)
    }

    /// `remote` 在扫描仓库时已知，可直接传入以便判定 URL 规则与凭据匹配
    pub fn resolve_with_remote(store: &Store, input: &str, remote: Option<&str>) -> Resolution {
        let input = input.trim();
        let as_url = is_url(input);

        let (normalized, remote_url) = if as_url {
            (input.to_string(), Some(input.to_string()))
        } else {
            (normalize_path(input), remote.map(|s| s.to_string()))
        };

        let mut matches = Vec::new();
        let mut winner: Option<&Rule> = None;
        let mut winner_won = false;

        for rule in store.rules.iter() {
            let p_label = store
                .profile(&rule.profile_id)
                .map(|p| p.label.clone())
                .unwrap_or_default();

            if !rule.enabled {
                matches.push(MatchInfo {
                    rule_id: rule.id.clone(),
                    kind: rule.kind,
                    kind_label: rule.kind.label().into(),
                    pattern: rule.pattern.clone(),
                    profile_label: p_label,
                    hit: false,
                    reason: "已停用".into(),
                });
                continue;
            }

            let (raw_hit, reason) = match rule.kind {
                RuleKind::Dir => {
                    if as_url {
                        (false, "URL 输入无法匹配目录规则".to_string())
                    } else {
                        let pat = normalize_path(&rule.pattern);
                        let hit = platform::path_starts_with(&normalized, &pat);
                        (
                            hit,
                            if hit {
                                "目录前缀匹配".into()
                            } else {
                                "目录不匹配".into()
                            },
                        )
                    }
                }
                RuleKind::RepoPin => {
                    if as_url {
                        (false, "URL 输入无法匹配单仓库绑定".to_string())
                    } else {
                        let pat = normalize_path(&rule.pattern);
                        let hit = platform::path_eq(&normalized, &pat);
                        (
                            hit,
                            if hit {
                                "单仓库精确匹配".into()
                            } else {
                                "不是这个仓库".into()
                            },
                        )
                    }
                }
                RuleKind::Url => match &remote_url {
                    Some(r) if r != "—" && !r.trim().is_empty() => {
                        let hit = glob_match(&rule.pattern, r);
                        (
                            hit,
                            if hit {
                                "remote URL 匹配".into()
                            } else {
                                "remote 不匹配".into()
                            },
                        )
                    }
                    _ => (false, "无 remote，无法判断".into()),
                },
            };

            let (display_hit, display_reason) = if raw_hit && !winner_won {
                winner = Some(rule);
                winner_won = true;
                (true, reason)
            } else if raw_hit {
                (
                    false,
                    format!(
                        "命中，但被更高优先级规则覆盖（{}）",
                        winner
                            .and_then(|w| store.profile(&w.profile_id))
                            .map(|p| p.label.clone())
                            .unwrap_or_else(|| p_label.clone())
                    ),
                )
            } else {
                (false, reason)
            };

            matches.push(MatchInfo {
                rule_id: rule.id.clone(),
                kind: rule.kind,
                kind_label: rule.kind.label().into(),
                pattern: rule.pattern.clone(),
                profile_label: p_label,
                hit: display_hit,
                reason: display_reason,
            });
        }

        let (profile, is_default) = match winner.and_then(|r| store.profile(&r.profile_id)) {
            Some(p) => (Some(p), false),
            None => (store.default_profile(), true),
        };

        let (profile_id, label, name, email, signing) = match profile {
            Some(p) => (
                p.id.clone(),
                p.label.clone(),
                p.user_name.clone(),
                p.user_email.clone(),
                p.signing,
            ),
            None => ("".into(), "未配置".into(), "".into(), "".into(), false),
        };

        let (cred, protocol_mismatch) = match profile {
            Some(p) => select_credential(p, remote_url.as_deref()),
            None => (None, None),
        };

        let has_ssh_cfg = profile
            .map(|p| !p.valid_ssh_credentials().is_empty())
            .unwrap_or(false);
        let ssh_command = if has_ssh_cfg && !profile_id.is_empty() {
            Some(format!(
                "ssh -F \"$HOME/.ssh/gam/{}.sshconfig\"",
                profile_id
            ))
        } else {
            None
        };

        let (auth_kind, ssh_alias, ssh_key, http_username, http_credential_url) = match cred {
            Some(c) if c.is_ssh() => (
                Some(AuthKind::Ssh),
                if c.alias.trim().is_empty() {
                    None
                } else {
                    Some(c.alias.clone())
                },
                if c.key_path.trim().is_empty() {
                    None
                } else {
                    Some(c.key_path.clone())
                },
                None,
                None,
            ),
            Some(c) if c.is_http() => (
                Some(c.auth),
                None,
                None,
                if c.username.trim().is_empty() {
                    None
                } else {
                    Some(c.username.clone())
                },
                if c.clean_host().is_empty() {
                    None
                } else {
                    Some(c.credential_url())
                },
            ),
            _ => (None, None, None, None, None),
        };

        let mut source_chain = vec![format!("user.name = {} · user.email = {}", name, email)];
        if let Some(w) = winner {
            source_chain.push(format!("  ← ~/.gitconfig.d/{}.gitconfig", w.profile_id));
            let cond = match w.kind {
                RuleKind::Dir | RuleKind::RepoPin => {
                    format!("{}{}", platform::gitdir_prefix(), ensure_slash(&w.pattern))
                }
                RuleKind::Url => format!("hasconfig:remote.*.url:{}", w.pattern),
            };
            source_chain.push(format!("  ← ~/.gitconfig  includeIf \"{}\"", cond));
        } else if !profile_id.is_empty() {
            source_chain.push(format!("  ← ~/.gitconfig.d/{}.gitconfig", profile_id));
            source_chain.push("  ← ~/.gitconfig  [include] 默认身份（未命中任何规则）".into());
        } else {
            source_chain.push("  ← ~/.gitconfig  [user] 默认值（未配置默认身份）".into());
        }

        if let (Some(u), Some(url)) = (&http_username, &http_credential_url) {
            source_chain.push(format!(
                "  ← [credential \"{}\"] username = {}（密码由{}按三元组隔离）",
                url,
                u,
                platform::credential_store_label()
            ));
        }
        if let Some(key) = &ssh_key {
            source_chain.push(format!(
                "  ← core.sshCommand → ~/.ssh/gam/{}.sshconfig (IdentityFile {})",
                profile_id, key
            ));
        }

        Resolution {
            input: input.to_string(),
            input_kind: if as_url { "url".into() } else { "path".into() },
            normalized,
            remote: remote_url,
            matches,
            winner_rule_id: winner.map(|r| r.id.clone()),
            profile_id,
            profile_label: label,
            user_name: name,
            user_email: email,
            is_default,
            auth_kind,
            ssh_alias,
            ssh_key,
            ssh_command,
            http_username,
            http_credential_url,
            effective_signing: signing,
            local_override_email: None,
            local_override_name: None,
            protocol_mismatch,
            source_chain,
            git_version_ok: crate::scan::hasconfig_supported(),
        }
    }

    /// 仓库体检用：拿仓库路径 + remote + 当前 email，判断状态（向后兼容接口）
    pub fn judge(
        store: &Store,
        path: &str,
        remote: Option<&str>,
        current_email: Option<&str>,
    ) -> (Resolution, RepoStatus) {
        Self::judge_full(store, path, remote, current_email, None)
    }

    /// 完整仓库体检判定：同时核对 email 与 name，并在无 remote 时仍能检出目录规则不匹配
    pub fn judge_full(
        store: &Store,
        path: &str,
        remote: Option<&str>,
        current_email: Option<&str>,
        current_name: Option<&str>,
    ) -> (Resolution, RepoStatus) {
        let res = Self::resolve_with_remote(store, path, remote);
        let has_remote = remote.map(|r| !r.trim().is_empty()).unwrap_or(false);
        let known_emails: Vec<&str> = store
            .profiles
            .iter()
            .map(|p| p.user_email.as_str())
            .collect();

        let status = match current_email.map(str::trim) {
            None | Some("") => {
                if !has_remote && res.is_default {
                    RepoStatus::NoRemote
                } else {
                    RepoStatus::Unclaimed
                }
            }
            Some(cur) => {
                let is_known = known_emails.iter().any(|e| *e == cur);
                let name_mismatch = current_name
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .map(|n| !res.user_name.is_empty() && n != res.user_name)
                    .unwrap_or(false);

                if !has_remote {
                    // 无 remote：如果命中了显式目录/单仓库规则且实际值不对，仍标为不匹配/未认领
                    if !res.is_default {
                        if !is_known {
                            RepoStatus::Unclaimed
                        } else if cur != res.user_email || name_mismatch {
                            RepoStatus::Mismatch
                        } else {
                            RepoStatus::NoRemote
                        }
                    } else {
                        RepoStatus::NoRemote
                    }
                } else if !is_known {
                    RepoStatus::Unclaimed
                } else if res.is_default {
                    if cur != res.user_email {
                        RepoStatus::Mismatch
                    } else {
                        RepoStatus::Unbound
                    }
                } else if cur == res.user_email && !name_mismatch {
                    RepoStatus::Ok
                } else {
                    RepoStatus::Mismatch
                }
            }
        };
        (res, status)
    }
}

/// 供外部（如仓库页）快速判断路径是否合法
pub fn looks_like_path(p: &str) -> bool {
    p.starts_with('/') || p.starts_with('~') || p.starts_with('.') || Path::new(p).is_absolute()
}
