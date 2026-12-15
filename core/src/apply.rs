//! 安全写盘：备份 → 原子写（fsync + rename）→ 回读与 git 语法校验；失败自动回滚，支持历史一键回滚。

use crate::model::*;
use crate::platform;
use crate::renderer::Renderer;
use serde::Serialize;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_BACKUPS: usize = 20;

#[derive(Debug, Clone, Serialize)]
pub struct FileChange {
    pub path: String,
    pub label: String,
    pub before: String,
    pub after: String,
    pub existed: bool,
    pub removed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApplyPlan {
    pub changes: Vec<FileChange>,
    pub backup_dir: Option<String>,
    pub conflicts: Vec<String>,
}

fn read_or_empty(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_default()
}

fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目录失败 {}: {}", parent.display(), e))?;
    }
    let tmp_name = format!(
        ".{}.{}.gam.tmp",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("cfg"),
        crate::scan::next_seq()
    );
    let tmp = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(tmp_name);
    {
        let mut f = File::create(&tmp).map_err(|e| format!("创建临时文件失败: {}", e))?;
        f.write_all(content.as_bytes())
            .map_err(|e| format!("写临时文件失败: {}", e))?;
        f.sync_all()
            .map_err(|e| format!("刷盘 fsync 失败: {}", e))?;
    }
    platform::rename_replace(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("原子替换失败: {}", e)
    })?;
    Ok(())
}

#[cfg(unix)]
fn tighten(p: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(meta) = fs::metadata(p) {
        let mut perm = meta.permissions();
        perm.set_mode(mode);
        let _ = fs::set_permissions(p, perm);
    }
}
#[cfg(not(unix))]
fn tighten(_p: &Path, _mode: u32) {}

fn is_ssh_path(p: &Path) -> bool {
    p.components().any(|c| c.as_os_str() == ".ssh")
}

/// 校验写入后的 ~/.gitconfig 能否被真实 git 无语法错误解析
fn verify_git_syntax(home: &Path) -> Result<(), String> {
    let cfg = home.join(".gitconfig");
    if !cfg.exists() {
        return Ok(());
    }
    let mut cmd = platform::silent_command("git");
    platform::apply_home_env(&mut cmd, home);
    let out = cmd
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_SYSTEM")
        .args(["config", "--global", "--list"])
        .output();
    match out {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            // exit code 1 且 stderr 为空表示配置项为空（合法）
            if err.is_empty() && o.status.code() == Some(1) {
                Ok(())
            } else {
                Err(format!("git 解析配置失败：{}", err))
            }
        }
        Err(_) => Ok(()), // 无 git 时跳过语法校验
    }
}

fn prune_backups(data_dir: &Path) {
    let list = Applier::backups(data_dir);
    if list.len() <= MAX_BACKUPS {
        return;
    }
    let dir = data_dir.join("backups");
    for old in &list[MAX_BACKUPS..] {
        let _ = fs::remove_dir_all(dir.join(old));
    }
}

pub struct Applier;

impl Applier {
    /// 只计算，不落盘 —— 用于 UI 的 diff 预览与「待应用变更数」计算
    pub fn plan(store: &Store, home: &Path) -> ApplyPlan {
        let mut changes = Vec::new();

        // 1. ~/.gitconfig（仅在确实有改动时纳入变更列表）
        let gitconfig = home.join(".gitconfig");
        let before = read_or_empty(&gitconfig);
        let after = Renderer::splice_gitconfig_with_home(&before, store, Some(home));
        let conflicts = Renderer::detect_external_conflicts(&after);
        if before != after || (!gitconfig.exists() && !store.profiles.is_empty()) {
            changes.push(FileChange {
                path: gitconfig.display().to_string(),
                label: "~/.gitconfig".into(),
                existed: gitconfig.exists(),
                before,
                after,
                removed: false,
            });
        }

        // 2. 身份 gitconfig 片段（~/.gitconfig.d/<id>.gitconfig）
        let frag_dir = home.join(".gitconfig.d");
        for p in &store.profiles {
            let f = frag_dir.join(format!("{}.gitconfig", p.id));
            let before = read_or_empty(&f);
            let after = Renderer::profile_fragment(p);
            if before != after || !f.exists() {
                changes.push(FileChange {
                    path: f.display().to_string(),
                    label: format!("~/.gitconfig.d/{}.gitconfig", p.id),
                    existed: f.exists(),
                    before,
                    after,
                    removed: false,
                });
            }
        }

        // 清理已删除身份的 gitconfig 片段
        if let Ok(rd) = fs::read_dir(&frag_dir) {
            let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            entries.sort();
            for path in entries {
                if path.extension().and_then(|e| e.to_str()) != Some("gitconfig") {
                    continue;
                }
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if stem.is_empty() {
                    continue;
                }
                if !store.profiles.iter().any(|p| p.id == stem) {
                    changes.push(FileChange {
                        path: path.display().to_string(),
                        label: format!("~/.gitconfig.d/{}.gitconfig", stem),
                        before: read_or_empty(&path),
                        after: String::new(),
                        existed: true,
                        removed: true,
                    });
                }
            }
        }

        // 3. 身份专属 SSH 配置（~/.ssh/gam/<id>.sshconfig）
        let ssh_gam_dir = home.join(".ssh").join("gam");
        let mut active_ssh_ids: Vec<String> = Vec::new();
        for p in &store.profiles {
            if let Some(after) = Renderer::profile_ssh_config(p, Some(home)) {
                active_ssh_ids.push(p.id.clone());
                let f = ssh_gam_dir.join(format!("{}.sshconfig", p.id));
                let before = read_or_empty(&f);
                if before != after || !f.exists() {
                    changes.push(FileChange {
                        path: f.display().to_string(),
                        label: format!("~/.ssh/gam/{}.sshconfig", p.id),
                        existed: f.exists(),
                        before,
                        after,
                        removed: false,
                    });
                }
            }
        }

        // 清理已删除或不再包含 SSH 凭据的 .sshconfig
        if let Ok(rd) = fs::read_dir(&ssh_gam_dir) {
            let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            entries.sort();
            for path in entries {
                if path.extension().and_then(|e| e.to_str()) != Some("sshconfig") {
                    continue;
                }
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if stem.is_empty() {
                    continue;
                }
                if !active_ssh_ids.iter().any(|id| id == stem) {
                    changes.push(FileChange {
                        path: path.display().to_string(),
                        label: format!("~/.ssh/gam/{}.sshconfig", stem),
                        before: read_or_empty(&path),
                        after: String::new(),
                        existed: true,
                        removed: true,
                    });
                }
            }
        }

        // 4. 若旧版 GAM 曾在 ~/.ssh/config 写入过受控区块，安全清理之；否则绝不碰 ~/.ssh/config
        let legacy_ssh = home.join(".ssh").join("config");
        if legacy_ssh.exists() {
            let before = read_or_empty(&legacy_ssh);
            let after = Renderer::strip_legacy_ssh_block(&before);
            if before != after {
                changes.push(FileChange {
                    path: legacy_ssh.display().to_string(),
                    label: "~/.ssh/config（清理旧版受控区块）".into(),
                    existed: true,
                    before,
                    after,
                    removed: false,
                });
            }
        }

        ApplyPlan {
            changes,
            backup_dir: None,
            conflicts,
        }
    }

    /// 执行：完整备份 + manifest 落盘 → 原子写 → 回读 + git 语法校验（任一步失败自动回滚）
    pub fn apply(store: &Store, home: &Path, data_dir: &Path) -> Result<ApplyPlan, String> {
        let mut plan = Self::plan(store, home);
        if plan.changes.is_empty() {
            return Ok(plan);
        }

        let backups_root = data_dir.join("backups");
        fs::create_dir_all(&backups_root)
            .map_err(|e| format!("创建备份根目录失败: {}", e))?;

        let mut backup_id = crate::scan::now_ms().to_string();
        if backups_root.join(&backup_id).exists() {
            backup_id = format!("{}_{}", backup_id, crate::scan::next_seq());
        }
        let backup = backups_root.join(&backup_id);
        fs::create_dir_all(&backup).map_err(|e| format!("创建备份目录失败: {}", e))?;

        // 阶段 1：先把所有将受影响的文件完整备份并落盘 manifest.json，确保中途失败也能回滚
        let mut manifest: Vec<serde_json::Value> = vec![];
        for (i, ch) in plan.changes.iter().enumerate() {
            if ch.existed {
                let name = format!(
                    "{:02}_{}",
                    i,
                    Path::new(&ch.path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("file")
                );
                fs::write(backup.join(&name), &ch.before)
                    .map_err(|e| format!("备份失败 {}: {}", ch.path, e))?;
                manifest.push(serde_json::json!({
                    "path": ch.path,
                    "backup": name,
                    "existed": true
                }));
            } else {
                manifest.push(serde_json::json!({
                    "path": ch.path,
                    "backup": null,
                    "existed": false
                }));
            }
        }
        atomic_write(
            &backup.join("manifest.json"),
            &serde_json::to_string_pretty(&manifest).unwrap_or_default(),
        )
        .map_err(|e| format!("写备份清单失败: {}", e))?;

        // 阶段 2：写入变更；任一失败立即自动回滚
        for ch in &plan.changes {
            let target = PathBuf::from(&ch.path);
            let step_res: Result<(), String> = if ch.removed {
                if target.exists() {
                    fs::remove_file(&target)
                        .map_err(|e| format!("删除过期片段失败 {}: {}", ch.path, e))
                } else {
                    Ok(())
                }
            } else {
                atomic_write(&target, &ch.after).map(|_| {
                    if is_ssh_path(&target) {
                        if let Some(p) = target.parent() {
                            tighten(p, 0o700);
                        }
                        tighten(&target, 0o600);
                    }
                })
            };

            if let Err(e) = step_res {
                let _ = Self::rollback(backup.to_str().unwrap_or(""));
                return Err(format!("写入失败，已自动回滚：{}", e));
            }
        }

        // 阶段 3：回读字节校验 + 真实 git 语法校验
        for ch in &plan.changes {
            if ch.removed {
                continue;
            }
            let on_disk = read_or_empty(Path::new(&ch.path));
            if on_disk != ch.after {
                let _ = Self::rollback(backup.to_str().unwrap_or(""));
                return Err(format!("写入校验失败，已自动回滚：{}", ch.path));
            }
        }
        if let Err(e) = verify_git_syntax(home) {
            let _ = Self::rollback(backup.to_str().unwrap_or(""));
            return Err(format!("{}，已自动回滚", e));
        }

        prune_backups(data_dir);
        plan.backup_dir = Some(backup.display().to_string());
        Ok(plan)
    }

    /// 按备份 ID 回滚（Tauri IPC 入口，防止路径穿越）
    pub fn rollback_by_id(data_dir: &Path, backup_id: &str) -> Result<usize, String> {
        let id = backup_id.trim();
        if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
            return Err("非法的备份 ID".into());
        }
        let dir = data_dir.join("backups").join(id);
        Self::rollback(&dir.display().to_string())
    }

    /// 回滚到某个备份目录（支持完整路径）
    pub fn rollback(backup_dir: &str) -> Result<usize, String> {
        let dir = Path::new(backup_dir);
        if !dir.exists() {
            return Err(format!("备份目录不存在：{}", backup_dir));
        }
        let manifest_raw = fs::read_to_string(dir.join("manifest.json"))
            .map_err(|e| format!("读取备份清单失败: {}", e))?;
        let manifest: Vec<serde_json::Value> =
            serde_json::from_str(&manifest_raw).map_err(|e| e.to_string())?;

        let mut n = 0;
        for item in manifest {
            let path = item["path"].as_str().unwrap_or("");
            if path.is_empty() {
                continue;
            }
            let existed = item["existed"].as_bool().unwrap_or(false);
            let target = PathBuf::from(path);
            if existed {
                if let Some(name) = item["backup"].as_str() {
                    let content = fs::read_to_string(dir.join(name))
                        .map_err(|e| format!("读取备份文件失败: {}", e))?;
                    atomic_write(&target, &content)?;
                    if is_ssh_path(&target) {
                        tighten(&target, 0o600);
                    }
                }
            } else if target.exists() {
                let _ = fs::remove_file(&target);
            }
            n += 1;
        }
        Ok(n)
    }

    /// 列出备份 ID（时间倒序）
    pub fn backups(data_dir: &Path) -> Vec<String> {
        let dir = data_dir.join("backups");
        let mut out = vec![];
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.path().is_dir() && e.path().join("manifest.json").exists() {
                    out.push(e.file_name().to_string_lossy().to_string());
                }
            }
        }
        out.sort_by(|a, b| {
            let na = a.split('_').next().and_then(|s| s.parse::<u128>().ok()).unwrap_or(0);
            let nb = b.split('_').next().and_then(|s| s.parse::<u128>().ok()).unwrap_or(0);
            nb.cmp(&na).then_with(|| b.cmp(a))
        });
        out
    }
}
