//! 跨平台底层工具：无黑窗子进程、可执行文件探测、Windows 路径规范化与原子替换。

use std::path::Path;
use std::process::Command;
#[cfg(windows)]
use std::collections::HashMap;
#[cfg(windows)]
use std::path::PathBuf;
#[cfg(windows)]
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 当前操作系统标识（"macos" | "windows" | "linux" ...）
pub fn os_name() -> &'static str {
    std::env::consts::OS
}

/// 生成 `includeIf` 的目录匹配前缀：Windows 大小写不敏感，用 `gitdir/i:`
pub fn gitdir_prefix() -> &'static str {
    #[cfg(windows)]
    {
        "gitdir/i:"
    }
    #[cfg(not(windows))]
    {
        "gitdir:"
    }
}

/// 系统凭据存储的人类可读名称
pub fn credential_store_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "系统钥匙串"
    }
    #[cfg(windows)]
    {
        "Windows 凭据管理器"
    }
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    {
        "系统凭据存储"
    }
}

/// 优先读取 `HOME`（与 Git for Windows 及单元测试保持一致），否则回退到 `USERPROFILE`
pub fn home_dir_env() -> Option<String> {
    std::env::var("HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::env::var("USERPROFILE")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
}

/// 去掉 Windows `std::fs::canonicalize` 返回的 `\\?\` / `\\?\UNC\` 扩展路径前缀，并在 Windows 上统一为 `/`
pub fn clean_path_str(raw: &str) -> String {
    #[cfg(windows)]
    {
        let stripped = if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
            format!("//{}", rest)
        } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            raw.to_string()
        };
        stripped.replace('\\', "/")
    }
    #[cfg(not(windows))]
    {
        raw.to_string()
    }
}

pub fn clean_path(p: &Path) -> String {
    clean_path_str(&p.display().to_string())
}

/// 判断字符串是否是 Windows 盘符根（如 `C:`），若是则补 `/` 成 `C:/`
pub fn fix_drive_root(s: &str) -> String {
    let b = s.as_bytes();
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        format!("{}/", s)
    } else {
        s.to_string()
    }
}

/// 跨平台路径相等判断（Windows 大小写不敏感）
pub fn path_eq(a: &str, b: &str) -> bool {
    #[cfg(windows)]
    {
        a.to_lowercase() == b.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

/// 跨平台路径前缀判断（Windows 大小写不敏感）
pub fn path_starts_with(path: &str, prefix: &str) -> bool {
    #[cfg(windows)]
    {
        path.to_lowercase().starts_with(&prefix.to_lowercase())
    }
    #[cfg(not(windows))]
    {
        path.starts_with(prefix)
    }
}

/// 在 Windows 上尝试按前缀（忽略大小写）剥离前缀，返回原始大小写的剩余后缀
pub fn strip_path_prefix<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    #[cfg(windows)]
    {
        let p_low = path.to_lowercase();
        let pref_low = prefix.to_lowercase();
        if p_low.starts_with(&pref_low) {
            // 仅在字节偏移对齐 UTF-8 边界时切片（ASCII 盘符与目录名总是对齐；若遇到罕见大小写字节长度变化字符则按字符计数）
            if path.is_char_boundary(prefix.len())
                && path[..prefix.len()].to_lowercase() == pref_low
            {
                return Some(&path[prefix.len()..]);
            }
            let pref_chars = prefix.chars().count();
            let mut idx = 0;
            for (i, (byte_idx, _)) in path.char_indices().enumerate() {
                if i == pref_chars {
                    idx = byte_idx;
                    break;
                }
            }
            if idx > 0 {
                return Some(&path[idx..]);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        path.strip_prefix(prefix)
    }
}

#[cfg(windows)]
fn find_in_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let with_ext = if exe_name.to_ascii_lowercase().ends_with(".exe") {
        exe_name.to_string()
    } else {
        format!("{}.exe", exe_name)
    };
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(&with_ext);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

#[cfg(windows)]
fn git_install_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(git_exe) = find_in_path("git") {
        // 例：C:\Program Files\Git\cmd\git.exe -> C:\Program Files\Git
        if let Some(root) = git_exe.parent().and_then(|p| p.parent()) {
            dirs.push(root.to_path_buf());
        }
    }
    for env_key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(pf) = std::env::var(env_key) {
            dirs.push(PathBuf::from(pf).join("Git"));
        }
    }
    if let Ok(local) = std::env::var("LocalAppData") {
        dirs.push(PathBuf::from(local).join("Programs").join("Git"));
    }
    dirs
}

#[cfg(windows)]
fn resolve_windows_program(program: &str) -> PathBuf {
    static CACHE: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(found) = cache.lock().unwrap().get(program).cloned() {
        return found;
    }

    let resolved = if let Some(p) = find_in_path(program) {
        p
    } else {
        let with_ext = if program.to_ascii_lowercase().ends_with(".exe") {
            program.to_string()
        } else {
            format!("{}.exe", program)
        };
        let mut hit = None;
        for root in git_install_dirs() {
            let subdirs: &[&str] = match program {
                "git" => &["cmd", "bin", "mingw64\\bin"],
                "ssh" | "ssh-keygen" | "ssh-add" => &["usr\\bin"],
                _ => &[],
            };
            for sub in subdirs {
                let cand = root.join(sub).join(&with_ext);
                if cand.is_file() {
                    hit = Some(cand);
                    break;
                }
            }
            if hit.is_some() {
                break;
            }
        }
        hit.unwrap_or_else(|| PathBuf::from(program))
    };

    cache
        .lock()
        .unwrap()
        .insert(program.to_string(), resolved.clone());
    resolved
}

/// 创建一个跨平台子进程：
/// - Windows 下附加 `CREATE_NO_WINDOW`，彻底避免 GUI 应用弹出闪烁黑框；
/// - Windows 下若 `git` / `ssh` / `ssh-keygen` / `ssh-add` 不在 PATH 中，自动回退探测 Git for Windows 内置路径。
pub fn silent_command(program: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let resolved = resolve_windows_program(program);
        let mut cmd = Command::new(resolved);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        Command::new(program)
    }
}

/// 为隔离 `HOME` 的 git 子进程设置一致的 home 环境变量（Windows 下同时设 `HOME` 和 `USERPROFILE`）
pub fn apply_home_env(cmd: &mut Command, home: &Path) {
    cmd.env("HOME", home);
    #[cfg(windows)]
    {
        cmd.env("USERPROFILE", home);
    }
}

/// 原子替换目标文件；Windows 下容忍杀软/索引器瞬时占用（短暂重试）并处理只读属性
pub fn rename_replace(tmp: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(not(windows))]
    {
        std::fs::rename(tmp, dst)
    }
    #[cfg(windows)]
    {
        let mut last_err = None;
        for attempt in 0..5 {
            match std::fs::rename(tmp, dst) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let retryable = matches!(
                        e.kind(),
                        std::io::ErrorKind::PermissionDenied
                    ) || matches!(e.raw_os_error(), Some(5) | Some(32) | Some(33));
                    if retryable && attempt < 4 {
                        // 若目标文件带只读属性，清除后再重试
                        if let Ok(meta) = std::fs::metadata(dst) {
                            let mut perms = meta.permissions();
                            if perms.readonly() {
                                perms.set_readonly(false);
                                let _ = std::fs::set_permissions(dst, perms);
                            }
                        }
                        std::thread::sleep(std::time::Duration::from_millis(25 * (attempt + 1)));
                        last_err = Some(e);
                        continue;
                    }
                    return Err(e);
                }
            }
        }
        Err(last_err.unwrap())
    }
}
