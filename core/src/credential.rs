//! HTTP / HTTPS 凭据管理：通过系统 Git 凭据助手（macOS 钥匙串 osxkeychain / Windows 凭据管理器 GCM）读写密码。
//!
//! 安全原则：
//! 1. **绝不在 store.json / ~/.gitconfig 存任何明文密码或 Token**；
//! 2. 只查询“是否已存密码”（bool），绝不把密码回传给前端；
//! 3. 不主动发起任何网络连接。

use crate::platform;
use std::io::Write;
use std::process::Stdio;

fn validate_field(name: &str, val: &str) -> Result<String, String> {
    let v = val.trim();
    if v.is_empty() {
        return Err(format!("{} 不能为空", name));
    }
    if v.contains('\n') || v.contains('\r') || v.contains('\0') {
        return Err(format!("{} 包含非法换行符", name));
    }
    Ok(v.to_string())
}

fn validate_protocol(proto: &str) -> Result<String, String> {
    let p = proto.trim().to_ascii_lowercase();
    match p.as_str() {
        "https" | "http" => Ok(p),
        _ => Err(format!("不支持的协议：{}（仅支持 https / http）", proto)),
    }
}

fn clean_host(host: &str) -> Result<String, String> {
    let mut h = host.trim();
    for pfx in ["https://", "http://"] {
        if let Some(rest) = h.strip_prefix(pfx) {
            h = rest;
            break;
        }
    }
    if let Some(at) = h.rfind('@') {
        h = &h[at + 1..];
    }
    h = h.split('/').next().unwrap_or(h).trim_end_matches('/');
    validate_field("主机地址", h)
}

fn run_helper(subcmd: &[&str], payload: &str) -> Result<(bool, String, String), String> {
    let mut cmd = platform::silent_command("git");
    cmd.args(subcmd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GCM_GUI_PROMPT", "false")
        .env("GCM_MODAL_PROMPT", "false")
        .env("GCM_PROVIDER", "generic")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法执行 git credential: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload.as_bytes())
            .map_err(|e| format!("写入凭据流失败: {}", e))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("等待 git credential 失败: {}", e))?;
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    ))
}

#[cfg(target_os = "macos")]
fn helper_cmd(action: &str) -> Vec<&'static str> {
    match action {
        "get" => vec!["credential-osxkeychain", "get"],
        "store" => vec!["credential-osxkeychain", "store"],
        "erase" => vec!["credential-osxkeychain", "erase"],
        _ => vec!["credential", "fill"],
    }
}

#[cfg(windows)]
fn is_gcm_helper(helper: Option<&str>) -> bool {
    match helper {
        Some(h) => {
            let l = h.to_ascii_lowercase();
            l == "manager"
                || l == "manager-core"
                || l.contains("credential-manager")
                || l.contains("git-credential-manager")
        }
        None => false,
    }
}

#[cfg(windows)]
fn uses_wincredman_store(helper: Option<&str>) -> bool {
    let Some(h) = helper else {
        return false;
    };
    let l = h.to_ascii_lowercase();
    if l == "wincred" || l.contains("credential-wincred") {
        return true;
    }
    if is_gcm_helper(Some(h)) {
        let store = platform::silent_command("git")
            .args(["config", "--get", "credential.credentialStore"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_ascii_lowercase())
            .unwrap_or_default();
        return store.is_empty() || store == "wincredman";
    }
    false
}

#[cfg(windows)]
fn helper_cmd(action: &str) -> Vec<&'static str> {
    let helper = git_credential_helper();
    if is_gcm_helper(helper.as_deref()) {
        match action {
            "get" => vec!["credential-manager", "get"],
            "store" => vec!["credential-manager", "store"],
            "erase" => vec!["credential-manager", "erase"],
            _ => vec!["credential", "fill"],
        }
    } else {
        match action {
            "get" => vec!["credential", "fill"],
            "store" => vec!["credential", "approve"],
            "erase" => vec!["credential", "reject"],
            _ => vec!["credential", "fill"],
        }
    }
}

#[cfg(all(not(target_os = "macos"), not(windows)))]
fn helper_cmd(action: &str) -> Vec<&'static str> {
    match action {
        "get" => vec!["credential", "fill"],
        "store" => vec!["credential", "approve"],
        "erase" => vec!["credential", "reject"],
        _ => vec!["credential", "fill"],
    }
}

/// Windows 凭据管理器纯本地离线查询（不触发任何网络探测或弹窗，只判断密码是否存在且非空）
#[cfg(windows)]
mod wincred {
    use std::ffi::c_void;

    const ERROR_NOT_FOUND: u32 = 1168;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct CredentialW {
        flags: u32,
        cred_type: u32,
        target_name: *const u16,
        comment: *const u16,
        last_written: FileTime,
        credential_blob_size: u32,
        credential_blob: *const u8,
        persist: u32,
        attribute_count: u32,
        attributes: *const c_void,
        target_alias: *const u16,
        user_name: *const u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredEnumerateW(
            filter: *const u16,
            flags: u32,
            count: *mut u32,
            credentials: *mut *mut *const CredentialW,
        ) -> i32;
        fn CredFree(buffer: *const c_void);
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLastError() -> u32;
    }

    unsafe fn wide_to_string(ptr: *const u16) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        Some(String::from_utf16_lossy(slice))
    }

    fn target_matches(target: &str, proto: &str, host: &str) -> bool {
        let mut t = target.trim().to_ascii_lowercase();
        if let Some(rest) = t.strip_prefix("legacygeneric:target=") {
            t = rest.to_string();
        }
        let Some(after_ns) = t.strip_prefix("git:") else {
            return false;
        };
        let pfx = format!("{}://", proto);
        let Some(after_proto) = after_ns.strip_prefix(&pfx) else {
            return false;
        };
        let authority = after_proto.trim_end_matches('/');
        let host_low = host.to_ascii_lowercase();
        if authority == host_low {
            return true;
        }
        if let Some((_, h)) = authority.rsplit_once('@') {
            return h == host_low;
        }
        false
    }

    pub fn has_password(proto: &str, host: &str, user: &str) -> Result<bool, String> {
        let filter: Vec<u16> = "git:*\0".encode_utf16().collect();
        let mut count: u32 = 0;
        let mut creds: *mut *const CredentialW = std::ptr::null_mut();

        let ok = unsafe { CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut creds) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_NOT_FOUND {
                return Ok(false);
            }
            return Err(format!("读取 Windows 凭据管理器失败 (错误码 {})", err));
        }

        let mut found = false;
        unsafe {
            let list = std::slice::from_raw_parts(creds, count as usize);
            for &ptr in list {
                if ptr.is_null() {
                    continue;
                }
                let cred = &*ptr;
                if cred.credential_blob_size == 0 {
                    continue;
                }
                let Some(target) = wide_to_string(cred.target_name) else {
                    continue;
                };
                if !target_matches(&target, proto, host) {
                    continue;
                }
                let Some(cred_user) = wide_to_string(cred.user_name) else {
                    continue;
                };
                if cred_user == user {
                    found = true;
                    break;
                }
            }
            CredFree(creds as *const c_void);
        }
        Ok(found)
    }
}

/// 读取当前 git 全局/系统生效的 credential.helper（如 macOS 的 osxkeychain、Windows 的 manager）
pub fn git_credential_helper() -> Option<String> {
    let out = platform::silent_command("git")
        .args(["config", "--get-all", "credential.helper"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let mut active: Option<String> = None;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let t = line.trim();
        if t.is_empty() {
            active = None;
        } else {
            active = Some(t.to_string());
        }
    }
    active
}

fn is_not_found_stderr(stderr: &str) -> bool {
    let l = stderr.to_ascii_lowercase();
    l.contains("terminal prompts disabled")
        || l.contains("could not read password")
        || l.contains("cannot prompt")
        || l.contains("interactivity has been disabled")
}

/// 检查系统凭据库中是否已保存该 (protocol, host, username) 的密码（只返回有无，绝不返回密码）
pub fn has_password(protocol: &str, host: &str, username: &str) -> Result<bool, String> {
    let proto = validate_protocol(protocol)?;
    let host = clean_host(host)?;
    let user = validate_field("用户名", username)?;

    #[cfg(windows)]
    {
        let helper = git_credential_helper();
        if uses_wincredman_store(helper.as_deref()) {
            return wincred::has_password(&proto, &host, &user);
        }
    }

    let payload = format!("protocol={}\nhost={}\nusername={}\n\n", proto, host, user);
    let (ok, stdout, stderr) = run_helper(&helper_cmd("get"), &payload)?;
    if stdout
        .lines()
        .any(|line| line.starts_with("password=") && line.len() > "password=".len())
    {
        return Ok(true);
    }
    if !ok && !stderr.is_empty() && !is_not_found_stderr(&stderr) {
        return Err(stderr);
    }
    Ok(false)
}

/// 将密码 / Personal Access Token 存入系统凭据库（先清除同键旧记录，避免重复条目）
pub fn set_password(protocol: &str, host: &str, username: &str, password: &str) -> Result<(), String> {
    let proto = validate_protocol(protocol)?;
    let host = clean_host(host)?;
    let user = validate_field("用户名", username)?;
    if password.is_empty() || password.contains('\n') || password.contains('\r') || password.contains('\0') {
        return Err("密码 / Token 不能为空且不能包含换行符".into());
    }
    let erase_payload = format!("protocol={}\nhost={}\nusername={}\n\n", proto, host, user);
    let _ = run_helper(&helper_cmd("erase"), &erase_payload);

    let store_payload = format!(
        "protocol={}\nhost={}\nusername={}\npassword={}\n\n",
        proto, host, user, password
    );
    let (ok, _, stderr) = run_helper(&helper_cmd("store"), &store_payload)?;
    if !ok {
        return Err(if stderr.is_empty() {
            format!("写入{}失败", platform::credential_store_label())
        } else {
            stderr
        });
    }
    Ok(())
}

/// 从系统凭据库删除该 (protocol, host, username) 的已存密码
pub fn delete_password(protocol: &str, host: &str, username: &str) -> Result<(), String> {
    let proto = validate_protocol(protocol)?;
    let host = clean_host(host)?;
    let user = validate_field("用户名", username)?;
    let payload = format!("protocol={}\nhost={}\nusername={}\n\n", proto, host, user);
    let (ok, _, stderr) = run_helper(&helper_cmd("erase"), &payload)?;
    if !ok {
        return Err(if stderr.is_empty() {
            format!("清除{}记录失败", platform::credential_store_label())
        } else {
            stderr
        });
    }
    Ok(())
}
