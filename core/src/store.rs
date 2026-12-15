//! App 侧存储：一份 versioned JSON，便于用户手改 / 备份 / 导出。

use crate::model::*;
use crate::platform;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct StoreFile {
    pub dir: PathBuf,
}

impl StoreFile {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        StoreFile {
            dir: dir.as_ref().to_path_buf(),
        }
    }
    pub fn path(&self) -> PathBuf {
        self.dir.join("store.json")
    }

    pub fn load(&self) -> Store {
        let p = self.path();
        if let Ok(s) = fs::read_to_string(&p) {
            match serde_json::from_str::<Store>(&s) {
                Ok(st) => return st,
                Err(_) => {
                    // 防止损坏的 store.json 被下次 save 静默覆写丢失：先留一份备份
                    let corrupt = self
                        .dir
                        .join(format!("store.json.corrupt.{}", crate::scan::now_ms()));
                    let _ = fs::copy(&p, corrupt);
                }
            }
        }
        Store::default()
    }

    pub fn save(&self, store: &Store) -> Result<(), String> {
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let s = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("store.json.tmp");
        {
            let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
            f.write_all(s.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        platform::rename_replace(&tmp, &self.path()).map_err(|e| e.to_string())
    }
}

/// 首次启动：从现有 git 配置推断出一个默认身份，让 App 不至于空着
pub fn bootstrap(home: &Path) -> Store {
    let mut store = Store::default();

    let name = git_global(home, "user.name").unwrap_or_else(|| "Your Name".into());
    let email = git_global(home, "user.email").unwrap_or_else(|| "you@example.com".into());

    let ssh_dir = home.join(".ssh");
    let mut keys: Vec<PathBuf> = vec![];
    if let Ok(rd) = fs::read_dir(&ssh_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if fname.ends_with(".pub")
                || fname == "config"
                || fname.starts_with("known_hosts")
                || fname.starts_with("authorized_keys")
            {
                continue;
            }
            if fname.starts_with("id_") {
                keys.push(p);
            }
        }
    }
    keys.sort();
    let pick = keys
        .iter()
        .find(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .contains("github")
        })
        .or_else(|| keys.first());

    let credentials = if let Some(k) = pick {
        vec![Credential {
            auth: AuthKind::Ssh,
            host: "github.com".into(),
            key_path: k.display().to_string(),
            alias: String::new(),
            port: None,
            ssh_user: None,
            username: String::new(),
        }]
    } else {
        vec![]
    };

    store.profiles.push(Profile {
        id: "p_default".into(),
        label: "默认身份".into(),
        platform: if credentials.is_empty() {
            Platform::Generic
        } else {
            Platform::Github
        },
        user_name: name,
        user_email: email,
        credentials,
        gpg_key_id: None,
        signing: false,
        color: "#d9532f".into(),
        is_default: true,
    });

    store.tags = vec![
        Tag {
            id: "t_work".into(),
            label: "工作".into(),
            color: "#d9532f".into(),
        },
        Tag {
            id: "t_personal".into(),
            label: "个人".into(),
            color: "#0f766e".into(),
        },
        Tag {
            id: "t_oss".into(),
            label: "开源".into(),
            color: "#2563eb".into(),
        },
    ];

    for cand in ["code", "work", "Projects", "dev", "workspace", "repos"] {
        let p = home.join(cand);
        if p.is_dir() {
            store.settings.scan_roots.push(format!("~/{}", cand));
        }
    }
    store
}

fn git_global(home: &Path, key: &str) -> Option<String> {
    let mut cmd = platform::silent_command("git");
    platform::apply_home_env(&mut cmd, home);
    let out = cmd
        .args(["config", "--global", "--get", key])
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
