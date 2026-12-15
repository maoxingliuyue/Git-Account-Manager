//! SSH Key 发现、生成与直连测试。**只读指纹与公钥，绝不复制或上传私钥。**

use crate::platform;
use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct KeyInfo {
    pub name: String,
    pub path: String,
    pub fingerprint: String,
    pub kind: String,
    pub perms_ok: bool,
    pub in_agent: bool,
    pub public_key: Option<String>,
}

fn key_fingerprint_and_kind(target: &Path) -> (String, String) {
    let out = platform::silent_command("ssh-keygen")
        .arg("-lf")
        .arg(target)
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            // "256 SHA256:xxx comment (ED25519)"
            let parts: Vec<&str> = s.split_whitespace().collect();
            let fp = parts.get(1).copied().unwrap_or("").to_string();
            let kind = s
                .rsplit('(')
                .next()
                .map(|x| x.trim_end_matches(')').trim().to_string())
                .unwrap_or_default();
            return (fp, kind);
        }
    }
    (String::new(), String::new())
}

fn key_kind_from_pub(pub_path: &Path) -> Option<String> {
    let s = std::fs::read_to_string(pub_path).ok()?;
    let t = s.split_whitespace().next()?.trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

fn looks_like_private_key(p: &Path) -> bool {
    let Ok(mut f) = File::open(p) else {
        return false;
    };
    let mut buf = [0u8; 64];
    let Ok(n) = f.read(&mut buf) else {
        return false;
    };
    let head = String::from_utf8_lossy(&buf[..n]);
    head.starts_with("-----BEGIN ") && head.contains("PRIVATE KEY")
}

fn agent_fingerprints() -> Vec<String> {
    let out = platform::silent_command("ssh-add").arg("-l").output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.split_whitespace().nth(1).map(|s| s.to_string()))
            .collect(),
        Err(_) => vec![],
    }
}

#[cfg(unix)]
fn perms_ok(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.permissions().mode() & 0o077 == 0)
        .unwrap_or(false)
}

#[cfg(windows)]
mod win_acl {
    use crate::platform;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    const SE_FILE_OBJECT: u32 = 1;
    const OWNER_SECURITY_INFORMATION: u32 = 0x0000_0001;
    const DACL_SECURITY_INFORMATION: u32 = 0x0000_0004;
    const SDDL_REVISION_1: u32 = 1;

    #[link(name = "advapi32")]
    extern "system" {
        fn GetNamedSecurityInfoW(
            object_name: *const u16,
            object_type: u32,
            security_info: u32,
            ppsid_owner: *mut *mut c_void,
            ppsid_group: *mut *mut c_void,
            pp_dacl: *mut *mut c_void,
            pp_sacl: *mut *mut c_void,
            pp_security_descriptor: *mut *mut c_void,
        ) -> u32;

        fn ConvertSecurityDescriptorToStringSecurityDescriptorW(
            security_descriptor: *const c_void,
            requested_string_sd_revision: u32,
            security_information: u32,
            string_security_descriptor: *mut *mut u16,
            string_security_descriptor_len: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    fn read_sddl(path: &Path) -> Option<String> {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);

        let mut sd: *mut c_void = std::ptr::null_mut();
        let sec_info = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        let rc = unsafe {
            GetNamedSecurityInfoW(
                wide.as_ptr(),
                SE_FILE_OBJECT,
                sec_info,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut sd,
            )
        };
        if rc != 0 || sd.is_null() {
            return None;
        }

        let mut sddl_ptr: *mut u16 = std::ptr::null_mut();
        let mut sddl_len: u32 = 0;
        let ok = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                sd,
                SDDL_REVISION_1,
                sec_info,
                &mut sddl_ptr,
                &mut sddl_len,
            )
        };
        unsafe {
            LocalFree(sd);
        }
        if ok == 0 || sddl_ptr.is_null() {
            return None;
        }

        let sddl = unsafe {
            let slice = std::slice::from_raw_parts(sddl_ptr, sddl_len as usize);
            let s = String::from_utf16_lossy(slice);
            LocalFree(sddl_ptr as *mut c_void);
            s.trim_end_matches('\0').to_string()
        };
        Some(sddl)
    }

    /// 检查私钥 NTFS ACL：与 OpenSSH for Windows 规则对齐，仅允许 Owner、SYSTEM (SY) 和 Administrators (BA)
    pub fn perms_ok(path: &Path) -> bool {
        let Some(sddl) = read_sddl(path) else {
            return true;
        };

        let owner_sid = sddl.strip_prefix("O:").map(|rest| {
            let end = rest
                .find("G:")
                .or_else(|| rest.find("D:"))
                .or_else(|| rest.find("S:"))
                .unwrap_or(rest.len());
            &rest[..end]
        });

        let Some(dacl_idx) = sddl.find("D:") else {
            return true;
        };
        let dacl_part = &sddl[dacl_idx + 2..];
        let dacl_end = dacl_part.find("S:").unwrap_or(dacl_part.len());
        let dacl = &dacl_part[..dacl_end];

        let mut rest = dacl;
        while let Some(open) = rest.find('(') {
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find(')') else {
                break;
            };
            let ace = &after_open[..close];
            let fields: Vec<&str> = ace.split(';').collect();
            if fields.len() >= 6 && fields[0] == "A" {
                let sid = fields[5];
                let allowed = sid == "SY"
                    || sid == "S-1-5-18"
                    || sid == "BA"
                    || sid == "S-1-5-32-544"
                    || owner_sid.map(|o| o == sid).unwrap_or(false);
                if !allowed {
                    return false;
                }
            }
            rest = &after_open[close + 1..];
        }
        true
    }

    fn current_user_sid() -> Option<String> {
        let out = platform::silent_command("whoami")
            .args(["/user", "/fo", "csv", "/nh"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let line = String::from_utf8_lossy(&out.stdout);
        // 格式："desktop\user","S-1-5-21-..."
        let sid = line.trim().rsplit(',').next()?.trim().trim_matches('"');
        if sid.starts_with("S-1-") {
            Some(sid.to_string())
        } else {
            None
        }
    }

    pub fn fix_permission(path: &Path) -> Result<(), String> {
        if !path.exists() {
            return Err(format!("私钥文件不存在：{}", path.display()));
        }
        let user_grant = if let Some(sid) = current_user_sid() {
            format!("*{}:(F)", sid)
        } else if let Ok(user) = std::env::var("USERNAME") {
            format!("{}:(F)", user)
        } else {
            return Err("无法确定当前 Windows 用户身份".into());
        };

        // 先 /reset 清掉所有显式挂载的宽泛 ACE（如 Everyone / Users），再关闭继承并仅授予本人、SYSTEM、Administrators
        let _ = platform::silent_command("icacls")
            .arg(path)
            .arg("/reset")
            .output();

        let out = platform::silent_command("icacls")
            .arg(path)
            .args([
                "/inheritance:r",
                "/grant:r",
                &user_grant,
                "/grant:r",
                "*S-1-5-18:(F)",
                "/grant:r",
                "*S-1-5-32-544:(F)",
            ])
            .output()
            .map_err(|e| format!("无法执行 icacls 修复权限: {}", e))?;

        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Err(format!(
                "收紧私钥权限失败: {}",
                if err.is_empty() { stdout } else { err }
            ));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn perms_ok(p: &Path) -> bool {
    win_acl::perms_ok(p)
}

#[cfg(all(not(unix), not(windows)))]
fn perms_ok(_p: &Path) -> bool {
    true
}

pub fn list_keys(home: &Path) -> Vec<KeyInfo> {
    let ssh_dir = home.join(".ssh");
    let agent = agent_fingerprints();
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(&ssh_dir) else {
        return out;
    };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if !p.is_file() {
            continue;
        }
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if name.starts_with('.')
            || name == "config"
            || name.starts_with("known_hosts")
            || name.starts_with("authorized_keys")
            || name.ends_with(".pub")
            || name.ends_with(".pem.pub")
        {
            continue;
        }
        let pub_path = ssh_dir.join(format!("{}.pub", name));
        let has_pub = pub_path.is_file();
        if !has_pub && !looks_like_private_key(&p) {
            continue;
        }
        let target_for_fp = if has_pub { &pub_path } else { &p };
        let (fp, fp_kind) = key_fingerprint_and_kind(target_for_fp);
        let kind = if has_pub {
            key_kind_from_pub(&pub_path).unwrap_or(fp_kind)
        } else {
            fp_kind
        };
        let public_key = if has_pub {
            std::fs::read_to_string(&pub_path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        } else {
            None
        };
        out.push(KeyInfo {
            name,
            path: p.display().to_string(),
            in_agent: !fp.is_empty() && agent.iter().any(|a| a == &fp),
            fingerprint: fp,
            kind,
            perms_ok: perms_ok(&p),
            public_key,
        });
    }
    out
}

/// 直接用 `-i <key>` 测试 SSH 连通性（无需先应用配置，也支持自定义端口与用户名）
pub fn test_key_direct(
    host: &str,
    key_path: &str,
    port: Option<u16>,
    ssh_user: Option<&str>,
) -> (bool, String) {
    let host = host.trim();
    if host.is_empty() {
        return (false, "主机地址不能为空".into());
    }
    let key = crate::resolver::expand_home(key_path);
    if !key.trim().is_empty() && !Path::new(&key).exists() {
        return (false, format!("私钥文件不存在：{}", key_path));
    }
    let user = ssh_user
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .unwrap_or("git");

    let mut cmd = platform::silent_command("ssh");
    cmd.args([
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=6",
        "-o",
        "StrictHostKeyChecking=accept-new",
        "-o",
        "IdentitiesOnly=yes",
    ]);
    if !key.trim().is_empty() {
        cmd.arg("-i").arg(&key);
    }
    if let Some(p) = port {
        if p > 0 {
            cmd.arg("-p").arg(p.to_string());
        }
    }
    cmd.arg(format!("{}@{}", user, host));

    match cmd.output() {
        Ok(o) => parse_ssh_test_output(&o.stdout, &o.stderr),
        Err(e) => (false, format!("无法执行 ssh: {}", e)),
    }
}

/// 兼容旧版按 Host 别名测试
pub fn test_connection(alias: &str) -> (bool, String) {
    let out = platform::silent_command("ssh")
        .args([
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=6",
            "-o",
            "StrictHostKeyChecking=accept-new",
            &format!("git@{}", alias.trim()),
        ])
        .output();
    match out {
        Ok(o) => parse_ssh_test_output(&o.stdout, &o.stderr),
        Err(e) => (false, format!("无法执行 ssh: {}", e)),
    }
}

fn parse_ssh_test_output(stdout: &[u8], stderr: &[u8]) -> (bool, String) {
    let out_s = String::from_utf8_lossy(stdout).trim().to_string();
    let err_s = String::from_utf8_lossy(stderr).trim().to_string();
    let combined = match (out_s.is_empty(), err_s.is_empty()) {
        (false, false) => format!("{}\n{}", out_s, err_s),
        (false, true) => out_s,
        (true, false) => err_s,
        (true, true) => String::new(),
    };
    let lower = combined.to_ascii_lowercase();
    let ok = combined.contains("Hi ")
        || lower.contains("successfully authenticated")
        || lower.contains("welcome to gitlab")
        || lower.contains("authenticated via ssh key")
        || lower.contains("logged in as");
    let first_meaningful = combined
        .lines()
        .find(|l| !l.trim().is_empty() && !l.starts_with("Warning: Permanently added"))
        .or_else(|| combined.lines().next())
        .unwrap_or(if ok { "认证成功" } else { "连接无输出" });
    (ok, first_meaningful.chars().take(240).collect())
}

/// 生成一把新的 ed25519 SSH 密钥（放在 `~/.ssh/<filename>`，自动收紧权限）
pub fn generate_key(home: &Path, filename: &str, comment: &str) -> Result<KeyInfo, String> {
    let name = filename.trim();
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.starts_with('.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err("文件名仅支持字母、数字、下划线、短横线和点".into());
    }

    let ssh_dir = home.join(".ssh");
    std::fs::create_dir_all(&ssh_dir).map_err(|e| format!("创建 ~/.ssh 失败: {}", e))?;
    let target = ssh_dir.join(name);
    if target.exists() {
        return Err(format!("密钥文件已存在：{}", target.display()));
    }

    let out = platform::silent_command("ssh-keygen")
        .args([
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            comment.trim(),
            "-f",
        ])
        .arg(&target)
        .output()
        .map_err(|e| format!("无法执行 ssh-keygen: {}", e))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("生成密钥失败: {}", err));
    }

    let _ = fix_permission(&target.display().to_string());
    let pub_path = ssh_dir.join(format!("{}.pub", name));
    let (fp, fp_kind) = key_fingerprint_and_kind(&pub_path);
    let kind = key_kind_from_pub(&pub_path).unwrap_or(fp_kind);
    let public_key = std::fs::read_to_string(&pub_path)
        .ok()
        .map(|s| s.trim().to_string());

    Ok(KeyInfo {
        name: name.to_string(),
        path: target.display().to_string(),
        fingerprint: fp,
        kind,
        perms_ok: perms_ok(&target),
        in_agent: false,
        public_key,
    })
}

#[cfg(unix)]
pub fn fix_permission(path: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let expanded = crate::resolver::expand_home(path);
    std::fs::set_permissions(&expanded, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
pub fn fix_permission(path: &str) -> Result<(), String> {
    let expanded = crate::resolver::expand_home(path);
    win_acl::fix_permission(Path::new(&expanded))
}

#[cfg(all(not(unix), not(windows)))]
pub fn fix_permission(_path: &str) -> Result<(), String> {
    Ok(())
}
