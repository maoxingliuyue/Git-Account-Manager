use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn default_color() -> String {
    "#d9532f".into()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Github,
    Gitlab,
    Gitee,
    Bitbucket,
    Generic,
}

impl Default for Platform {
    fn default() -> Self {
        Platform::Generic
    }
}

impl Platform {
    pub fn label(&self) -> &'static str {
        match self {
            Platform::Github => "GitHub",
            Platform::Gitlab => "GitLab",
            Platform::Gitee => "Gitee",
            Platform::Bitbucket => "Bitbucket",
            Platform::Generic => "其他",
        }
    }
    pub fn default_host(&self) -> Option<&'static str> {
        match self {
            Platform::Github => Some("github.com"),
            Platform::Gitlab => Some("gitlab.com"),
            Platform::Gitee => Some("gitee.com"),
            Platform::Bitbucket => Some("bitbucket.org"),
            Platform::Generic => None,
        }
    }
}

/// 凭据认证方式：支持 SSH Key 与 HTTP/HTTPS 账号密码（macOS 钥匙串按 (协议, 主机, 用户名) 隔离）
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuthKind {
    Ssh,
    Https,
    Http,
}

impl Default for AuthKind {
    fn default() -> Self {
        AuthKind::Ssh
    }
}

impl AuthKind {
    pub fn label(&self) -> &'static str {
        match self {
            AuthKind::Ssh => "SSH",
            AuthKind::Https => "HTTPS",
            AuthKind::Http => "HTTP",
        }
    }
    pub fn protocol(&self) -> &'static str {
        match self {
            AuthKind::Ssh => "ssh",
            AuthKind::Https => "https",
            AuthKind::Http => "http",
        }
    }
}

/// 一条平台凭据。一个身份可绑多条（1:N，可混用 HTTPS 与 SSH）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Credential {
    /// 认证方式（旧版 store.json 无此字段时默认 ssh）
    #[serde(default)]
    pub auth: AuthKind,
    /// 目标主机，如 github.com、gitee.com、bitbucket.company.com:7990
    pub host: String,
    /// SSH 私钥路径（auth == Ssh）
    #[serde(default)]
    pub key_path: String,
    /// 可选 SSH Host 别名（兼容旧版与自定义 remote 别名）
    #[serde(default)]
    pub alias: String,
    /// 可选 SSH 自定义端口（默认 22）
    #[serde(default)]
    pub port: Option<u16>,
    /// 可选 SSH 登录用户（默认 git）
    #[serde(default)]
    pub ssh_user: Option<String>,
    /// HTTP/HTTPS 登录用户名（写入 credential.<url>.username；密码由系统钥匙串保管）
    #[serde(default)]
    pub username: String,
}

impl Credential {
    pub fn is_ssh(&self) -> bool {
        self.auth == AuthKind::Ssh
    }

    pub fn is_http(&self) -> bool {
        matches!(self.auth, AuthKind::Https | AuthKind::Http)
    }

    /// 去掉不小心粘贴进来的协议头和尾部路径
    pub fn clean_host(&self) -> String {
        let mut h = self.host.trim();
        for pfx in ["https://", "http://", "ssh://"] {
            if let Some(rest) = h.strip_prefix(pfx) {
                h = rest;
                break;
            }
        }
        if let Some(at) = h.rfind('@') {
            h = &h[at + 1..];
        }
        h = h.split('/').next().unwrap_or(h);
        h.trim_end_matches('/').to_string()
    }

    /// SSH 主机名（不含 :port）
    pub fn ssh_hostname(&self) -> String {
        let h = self.clean_host();
        if let Some((host_part, port_part)) = h.rsplit_once(':') {
            if port_part.parse::<u16>().is_ok() {
                return host_part.to_string();
            }
        }
        h
    }

    /// SSH 端口（优先使用 port 字段，否则解析 host 中的 :port）
    pub fn effective_ssh_port(&self) -> Option<u16> {
        if let Some(p) = self.port {
            if p > 0 {
                return Some(p);
            }
        }
        let h = self.clean_host();
        if let Some((_, port_part)) = h.rsplit_once(':') {
            if let Ok(p) = port_part.parse::<u16>() {
                if p > 0 {
                    return Some(p);
                }
            }
        }
        None
    }

    pub fn effective_ssh_user(&self) -> &str {
        match self.ssh_user.as_deref().map(str::trim) {
            Some(u) if !u.is_empty() => u,
            _ => "git",
        }
    }

    /// HTTP/HTTPS 的 `[credential "<url>"]` 键，如 `https://github.com`
    pub fn credential_url(&self) -> String {
        format!("{}://{}", self.auth.protocol(), self.clean_host())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub platform: Platform,
    pub user_name: String,
    pub user_email: String,
    #[serde(default)]
    pub credentials: Vec<Credential>,
    #[serde(default)]
    pub gpg_key_id: Option<String>,
    #[serde(default)]
    pub signing: bool,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub is_default: bool,
}

impl Profile {
    pub fn valid_ssh_credentials(&self) -> Vec<&Credential> {
        self.credentials
            .iter()
            .filter(|c| c.is_ssh() && !c.clean_host().is_empty() && !c.key_path.trim().is_empty())
            .collect()
    }

    pub fn valid_http_credentials(&self) -> Vec<&Credential> {
        self.credentials
            .iter()
            .filter(|c| c.is_http() && !c.clean_host().is_empty() && !c.username.trim().is_empty())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    /// includeIf "gitdir:<pattern>"
    Dir,
    /// includeIf "hasconfig:remote.*.url:<pattern>"
    Url,
    /// 单仓库绑定：includeIf "gitdir:<绝对路径>/"，优先级置顶
    RepoPin,
}

impl RuleKind {
    pub fn label(&self) -> &'static str {
        match self {
            RuleKind::Dir => "目录",
            RuleKind::Url => "远程 URL",
            RuleKind::RepoPin => "单仓库",
        }
    }
}

/// `rules` 中的顺序即优先级：**索引 0 最高**。
/// 生成配置时按**逆序**写入，利用 git "后出现者覆盖" 的语义保持一致。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub profile_id: String,
    pub kind: RuleKind,
    pub pattern: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

/// 仓库标签：纯粹是"给人看的分类"，不参与身份解析。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: String,
    pub label: String,
    #[serde(default = "default_color")]
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub scan_roots: Vec<String>,
    #[serde(default = "yes")]
    pub guard_enabled: bool,
    /// "block" | "warn"
    #[serde(default = "default_guard_mode")]
    pub guard_mode: String,
}

fn default_guard_mode() -> String {
    "block".into()
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            scan_roots: vec![],
            guard_enabled: true,
            guard_mode: "block".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Store {
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// 标签注册表
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// 仓库绝对路径 -> 标签 id（一个仓库只允许一个标签）
    #[serde(default, deserialize_with = "de_single_tag_map")]
    pub repo_tags: BTreeMap<String, String>,
    /// 已移出管理的仓库（绝对路径）。只影响扫描与展示，不动磁盘文件。
    #[serde(default)]
    pub ignored_repos: Vec<String>,
    #[serde(default)]
    pub settings: Settings,
}

fn one() -> u32 {
    1
}

impl Default for Store {
    fn default() -> Self {
        Store {
            version: 1,
            profiles: vec![],
            rules: vec![],
            tags: vec![],
            repo_tags: Default::default(),
            ignored_repos: vec![],
            settings: Settings::default(),
        }
    }
}

impl Store {
    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
    pub fn default_profile(&self) -> Option<&Profile> {
        self.profiles
            .iter()
            .find(|p| p.is_default)
            .or_else(|| self.profiles.first())
    }
    pub fn set_default(&mut self, id: &str) {
        for p in &mut self.profiles {
            p.is_default = p.id == id;
        }
    }
    pub fn rules_of(&self, profile_id: &str) -> Vec<&Rule> {
        self.rules.iter().filter(|r| r.profile_id == profile_id).collect()
    }
}

// ---------------- 解析结果 ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchInfo {
    pub rule_id: String,
    pub kind: RuleKind,
    pub kind_label: String,
    pub pattern: String,
    pub profile_label: String,
    pub hit: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Resolution {
    pub input: String,
    pub input_kind: String, // "path" | "url"
    pub normalized: String,
    pub remote: Option<String>,
    pub matches: Vec<MatchInfo>,
    pub winner_rule_id: Option<String>,
    pub profile_id: String,
    pub profile_label: String,
    pub user_name: String,
    pub user_email: String,
    pub is_default: bool,
    pub auth_kind: Option<AuthKind>,
    pub ssh_alias: Option<String>,
    pub ssh_key: Option<String>,
    pub ssh_command: Option<String>,
    pub http_username: Option<String>,
    pub http_credential_url: Option<String>,
    pub effective_signing: bool,
    pub local_override_email: Option<String>,
    pub local_override_name: Option<String>,
    pub protocol_mismatch: Option<String>,
    pub source_chain: Vec<String>,
    pub git_version_ok: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoStatus {
    Ok,
    Mismatch,
    Unbound,
    Unclaimed,
    NoRemote,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoEntry {
    pub path: String,
    pub remote: Option<String>,
    pub remote_protocol: Option<String>,
    pub current_name: Option<String>,
    pub current_email: Option<String>,
    pub current_source: Option<String>,
    pub current_scope: Option<String>,
    pub has_local_override: bool,
    pub expected_profile_id: String,
    pub expected_label: String,
    pub expected_name: String,
    pub expected_email: String,
    pub expected_auth_summary: Option<String>,
    pub winner_rule_id: Option<String>,
    pub auth_warning: Option<String>,
    pub status: RepoStatus,
    #[serde(default)]
    pub tag_id: Option<String>,
    pub fixed: bool,
}

/// 兼容两种写法：字符串，或早期的字符串数组（取第一个）
fn de_single_tag_map<'de, D>(d: D) -> Result<BTreeMap<String, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    let raw: BTreeMap<String, OneOrMany> = BTreeMap::deserialize(d)?;
    Ok(raw
        .into_iter()
        .filter_map(|(k, v)| match v {
            OneOrMany::One(s) => Some((k, s)),
            OneOrMany::Many(v) => v.into_iter().next().map(|s| (k, s)),
        })
        .collect())
}
