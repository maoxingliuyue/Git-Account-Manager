//! 配置生成：把 App 的意图翻译成 git / ssh 原生配置。
//!
//! 四个不变式：
//! 1. 只改 BEGIN/END 受控区块，区块外内容逐字节保留（行级 splice，不 parse→serialize）。
//! 2. 默认身份通过 `[include]` 写在受控区块最前，规则按**逆序**写入 `[includeIf]` ——
//!    充分利用 git「后者覆盖前者」的语义，与 store 索引 0 最高优先级严格对齐。
//! 3. SSH Key 改为每个身份独立的 `~/.ssh/gam/<profile_id>.sshconfig`，通过单值配置
//!    `core.sshCommand` 加载（彻底解决 `url.*.insteadOf` 在嵌套规则下优先级反转的 bug），
//!    并且用 `Match !host ... Include ~/.ssh/config` 防止旧 `~/.ssh/config` 里的密钥串味。
//! 4. HTTP / HTTPS 凭据通过 `[credential "<proto>://<host>"] username = ...` 写入身份片段，
//!    配合系统钥匙串按 `(协议, 主机, 用户名)` 三元组隔离密码，不落任何明文密码。

use crate::model::*;
use crate::platform;
use std::collections::BTreeSet;
use std::path::Path;

pub const BEGIN: &str = "# >>> git-account-manager (managed) >>>";
pub const END: &str = "# <<< git-account-manager (managed) <<<";
pub const SSH_BEGIN: &str = "# >>> git-account-manager (managed) >>>";
pub const SSH_END: &str = "# <<< git-account-manager (managed) <<<";

pub struct Renderer;

fn sanitize_line(s: &str) -> String {
    s.replace(['\r', '\n', '\0'], " ").trim().to_string()
}

fn escape_gitconfig_header(s: &str) -> String {
    sanitize_line(s).replace('\\', "\\\\").replace('"', "\\\"")
}

fn compress_home_for_path(p: &str, home: Option<&Path>) -> String {
    let p_clean = platform::clean_path_str(p);
    let home_str = home
        .map(platform::clean_path)
        .or_else(|| platform::home_dir_env().map(|h| platform::clean_path_str(&h)));
    if let Some(h) = home_str {
        let h_clean = h.trim_end_matches('/');
        if !h_clean.is_empty() {
            let prefix = format!("{}/", h_clean);
            if let Some(rest) = platform::strip_path_prefix(&p_clean, &prefix) {
                return format!("~/{}", rest);
            }
            if platform::path_eq(&p_clean, h_clean) {
                return "~".into();
            }
        }
    }
    p_clean
}

fn expand_home_with(p: &str, home: Option<&Path>) -> String {
    let p = p.trim();
    if let Some(h) = home {
        let hs = platform::clean_path(h);
        let hs = hs.trim_end_matches('/');
        if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
            return format!("{}/{}", hs, platform::clean_path_str(rest));
        }
        if p == "~" {
            return hs.to_string();
        }
        return platform::clean_path_str(p);
    }
    crate::resolver::expand_home(p)
}

/// 生成 `gitdir:` / `gitdir/i:` 用的规范化路径：
/// 若真实路径涉及软链接（如 macOS `/var` → `/private/var` 或外置盘软链 / Windows 8.3 短路径），
/// 展开为 canonical 正斜杠绝对路径，避免 git 评估 `gitdir:` 静默失效。
fn gitdir_pattern(pattern: &str, home: Option<&Path>) -> String {
    let raw = pattern.trim();
    let expanded = expand_home_with(raw, home);
    let canon = crate::resolver::canonicalize_best_effort(&expanded);

    // 如果 HOME 本身不是软链接且 canon 落在 HOME 下，压缩成 ~/ 更易读
    let home_path = home
        .map(|h| h.to_path_buf())
        .or_else(|| platform::home_dir_env().map(std::path::PathBuf::from));
    let out = if let Some(hp) = home_path {
        let hp_raw = platform::clean_path(&hp);
        let hp_canon = std::fs::canonicalize(&hp)
            .map(|c| platform::clean_path(&c))
            .unwrap_or_else(|_| hp_raw.clone());
        if platform::path_eq(hp_raw.trim_end_matches('/'), hp_canon.trim_end_matches('/')) {
            compress_home_for_path(&canon, Some(&hp))
        } else {
            canon
        }
    } else {
        canon
    };

    crate::resolver::ensure_slash(&out)
}

impl Renderer {
    /// 主配置的受控区块（默认身份 `[include]` + 全部逆序 `[includeIf]`）
    pub fn managed_block(store: &Store) -> String {
        Self::managed_block_with_home(store, None)
    }

    pub fn managed_block_with_home(store: &Store, home: Option<&Path>) -> String {
        let mut out = String::new();
        out.push_str(BEGIN);
        out.push('\n');
        out.push_str("# 此区块由 Git 账号管理器自动生成，手工修改会在下次应用时被覆盖\n");

        if let Some(dp) = store.default_profile() {
            out.push_str("[include]\n");
            out.push_str(&format!("\tpath = ~/.gitconfig.d/{}.gitconfig\n", sanitize_line(&dp.id)));
        }

        // 逆序：低优先级先写，高优先级后写（后者覆盖前者）
        for rule in store.rules.iter().rev() {
            if !rule.enabled {
                continue;
            }
            if store.profile(&rule.profile_id).is_none() {
                continue;
            }
            let cond = match rule.kind {
                RuleKind::Dir | RuleKind::RepoPin => {
                    format!("{}{}", platform::gitdir_prefix(), gitdir_pattern(&rule.pattern, home))
                }
                RuleKind::Url => format!("hasconfig:remote.*.url:{}", sanitize_line(&rule.pattern)),
            };
            out.push_str(&format!("[includeIf \"{}\"]\n", escape_gitconfig_header(&cond)));
            out.push_str(&format!(
                "\tpath = ~/.gitconfig.d/{}.gitconfig\n",
                sanitize_line(&rule.profile_id)
            ));
        }

        out.push_str(END);
        out.push('\n');
        out
    }

    /// 单个身份片段（`~/.gitconfig.d/<id>.gitconfig`）
    pub fn profile_fragment(profile: &Profile) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "# 由 Git 账号管理器生成 · {}\n",
            sanitize_line(&profile.label)
        ));
        out.push_str("[user]\n");
        out.push_str(&format!("\tname = {}\n", sanitize_line(&profile.user_name)));
        out.push_str(&format!("\temail = {}\n", sanitize_line(&profile.user_email)));
        if profile.signing {
            if let Some(k) = &profile.gpg_key_id {
                let k = sanitize_line(k);
                if !k.is_empty() {
                    out.push_str(&format!("\tsigningkey = {}\n", k));
                }
            }
        }
        // 显式输出 gpgsign，防止低优先级规则开启的 GPG 签名泄漏到高优先级身份
        out.push_str("[commit]\n");
        out.push_str(&format!(
            "\tgpgsign = {}\n",
            if profile.signing { "true" } else { "false" }
        ));

        // 显式输出 core.sshCommand：单值配置保证高优先级严格覆盖低优先级
        out.push_str("[core]\n");
        if !profile.valid_ssh_credentials().is_empty() {
            out.push_str(&format!(
                "\tsshCommand = ssh -F \\\"$HOME/.ssh/gam/{}.sshconfig\\\"\n",
                sanitize_line(&profile.id)
            ));
        } else {
            out.push_str("\tsshCommand = ssh\n");
        }

        // HTTP / HTTPS 凭据：按 (协议, 主机, 用户名) 隔离 macOS 钥匙串
        let mut seen_urls = BTreeSet::new();
        for c in profile.valid_http_credentials() {
            let url = c.credential_url();
            if !seen_urls.insert(url.to_ascii_lowercase()) {
                continue;
            }
            out.push_str(&format!(
                "[credential \"{}\"]\n",
                escape_gitconfig_header(&url)
            ));
            out.push_str(&format!("\tusername = {}\n", sanitize_line(&c.username)));
        }

        out
    }

    /// 单个身份专属的 SSH 配置文件（`~/.ssh/gam/<id>.sshconfig`），仅在含 SSH 凭据时返回 Some
    pub fn profile_ssh_config(profile: &Profile, home: Option<&Path>) -> Option<String> {
        let ssh_creds = profile.valid_ssh_credentials();
        if ssh_creds.is_empty() {
            return None;
        }

        let mut out = String::new();
        out.push_str(&format!(
            "# 由 Git 账号管理器生成 · {}\n",
            sanitize_line(&profile.label)
        ));
        out.push_str("# 通过 core.sshCommand 加载，仅在命中此身份时生效，不污染 ~/.ssh/config\n\n");
        #[cfg(target_os = "macos")]
        {
            // 放在文件顶层，确保连接未命中任何 Host 块的主机时 OpenSSH 也能安全忽略 UseKeychain
            out.push_str("IgnoreUnknown UseKeychain\n\n");
        }

        let mut managed_patterns: Vec<String> = Vec::new();
        let mut seen_hosts = BTreeSet::new();

        for c in ssh_creds {
            let hostname = sanitize_line(&c.ssh_hostname());
            if hostname.is_empty() || !seen_hosts.insert(hostname.to_ascii_lowercase()) {
                continue;
            }
            let alias = sanitize_line(&c.alias);
            let mut host_patterns = vec![hostname.clone()];
            if !alias.is_empty() && !alias.eq_ignore_ascii_case(&hostname) {
                host_patterns.push(alias);
            }
            for pat in &host_patterns {
                managed_patterns.push(pat.clone());
            }

            let key_display = compress_home_for_path(&sanitize_line(&c.key_path), home);
            out.push_str(&format!("Host {}\n", host_patterns.join(" ")));
            out.push_str(&format!("\tHostName {}\n", hostname));
            out.push_str(&format!("\tUser {}\n", sanitize_line(c.effective_ssh_user())));
            if let Some(port) = c.effective_ssh_port() {
                out.push_str(&format!("\tPort {}\n", port));
            }
            out.push_str(&format!("\tIdentityFile \"{}\"\n", key_display.replace('"', "")));
            out.push_str("\tIdentitiesOnly yes\n");
            out.push_str("\tAddKeysToAgent yes\n");
            #[cfg(target_os = "macos")]
            {
                out.push_str("\tUseKeychain yes\n");
            }
            out.push('\n');
        }

        if managed_patterns.is_empty() {
            return None;
        }

        // 仅对未被此身份接管的其他主机回退读取用户原有 ~/.ssh/config，防止原有密钥串味
        out.push_str(&format!("Match !host {}\n", managed_patterns.join(",")));
        out.push_str("\tInclude ~/.ssh/config\n");
        Some(out)
    }

    /// 清理旧版本 GAM 写入 `~/.ssh/config` 的受控区块；若本就不存在则原样返回
    pub fn strip_legacy_ssh_block(original: &str) -> String {
        if let Some(b) = original.find(SSH_BEGIN) {
            if let Some(e_rel) = original[b..].find(SSH_END) {
                let e = b + e_rel + SSH_END.len();
                let before = original[..b].trim_end_matches(['\r', '\n']);
                let after = original[e..].trim_start_matches(['\r', '\n']);
                return match (before.is_empty(), after.is_empty()) {
                    (true, true) => String::new(),
                    (true, false) => after.to_string(),
                    (false, true) => format!("{}\n", before),
                    (false, false) => format!("{}\n\n{}", before, after),
                };
            }
        }
        original.to_string()
    }

    /// 把受控区块 splice 进已有文件，区块外内容一个字节都不动
    pub fn splice(original: &str, block: &str, begin: &str, end: &str) -> String {
        if let Some(b) = original.find(begin) {
            if let Some(e_rel) = original[b..].find(end) {
                let e = b + e_rel + end.len();
                let mut s = String::new();
                s.push_str(&original[..b]);
                s.push_str(block);
                s.push_str(original[e..].trim_start_matches(['\r', '\n']));
                return s;
            }
        }
        if original.trim().is_empty() {
            return block.to_string();
        }
        format!("{}\n\n{}", original.trim_end(), block)
    }

    pub fn splice_gitconfig(original: &str, store: &Store) -> String {
        Self::splice_gitconfig_with_home(original, store, None)
    }

    pub fn splice_gitconfig_with_home(original: &str, store: &Store, home: Option<&Path>) -> String {
        Self::splice(original, &Self::managed_block_with_home(store, home), BEGIN, END)
    }

    /// 检测 `~/.gitconfig` 受控区块之外是否有可能覆盖 GAM 的配置（特别是位于受控区块之后的配置）
    pub fn detect_external_conflicts(gitconfig_content: &str) -> Vec<String> {
        let mut warnings = Vec::new();
        let (before, after) = if let Some(b) = gitconfig_content.find(BEGIN) {
            if let Some(e_rel) = gitconfig_content[b..].find(END) {
                let e = b + e_rel + END.len();
                (&gitconfig_content[..b], &gitconfig_content[e..])
            } else {
                (gitconfig_content, "")
            }
        } else {
            (gitconfig_content, "")
        };

        let check_section = |text: &str, is_after: bool, out: &mut Vec<String>| {
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with('#') || t.starts_with(';') {
                    continue;
                }
                let lower = t.to_ascii_lowercase();
                if lower.starts_with("[user]") {
                    if is_after {
                        out.push("~/.gitconfig 在受控区块之后存在手写的 [user]，会覆盖所有 GAM 身份规则，建议移到区块上方或删掉。".into());
                    }
                } else if lower.starts_with("[includeif ") && is_after {
                    out.push(format!(
                        "~/.gitconfig 在受控区块之后存在手写的 {}，可能会覆盖 GAM 规则。",
                        t
                    ));
                } else if lower.starts_with("[credential") && is_after {
                    out.push(format!(
                        "~/.gitconfig 在受控区块之后存在手写的 {}，可能会覆盖 GAM 凭据。",
                        t
                    ));
                }
            }
        };

        check_section(before, false, &mut warnings);
        check_section(after, true, &mut warnings);
        warnings
    }
}
