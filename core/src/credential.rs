//! HTTP / HTTPS 凭据管理：通过系统 Git 凭据助手（macOS 钥匙串 osxkeychain）读写密码。
//!
//! 安全原则：
//! 1. **绝不在 store.json / ~/.gitconfig 存任何明文密码或 Token**；
//! 2. 只查询“是否已存密码”（bool），绝不把密码回传给前端；
//! 3. 不主动发起任何网络连接。

use std::io::Write;
use std::process::{Command, Stdio};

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
    let mut child = Command::new("git")
        .args(subcmd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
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

#[cfg(not(target_os = "macos"))]
fn helper_cmd(action: &str) -> Vec<&'static str> {
    match action {
        "get" => vec!["credential", "fill"],
        "store" => vec!["credential", "approve"],
        "erase" => vec!["credential", "reject"],
        _ => vec!["credential", "fill"],
    }
}

/// 读取当前 git 全局/系统生效的 credential.helper（如 osxkeychain）
pub fn git_credential_helper() -> Option<String> {
    let out = Command::new("git")
        .args(["config", "--get-all", "credential.helper"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let last = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .last()?
        .to_string();
    Some(last)
}

/// 检查钥匙串中是否已保存该 (protocol, host, username) 的密码（只返回有无，绝不返回密码）
pub fn has_password(protocol: &str, host: &str, username: &str) -> Result<bool, String> {
    let proto = validate_protocol(protocol)?;
    let host = clean_host(host)?;
    let user = validate_field("用户名", username)?;
    let payload = format!("protocol={}\nhost={}\nusername={}\n\n", proto, host, user);
    let (ok, stdout, stderr) = run_helper(&helper_cmd("get"), &payload)?;
    if !ok && !stderr.is_empty() {
        return Err(stderr);
    }
    Ok(stdout
        .lines()
        .any(|line| line.starts_with("password=") && line.len() > "password=".len()))
}

/// 将密码 / Personal Access Token 存入系统钥匙串（先清除同键旧记录，避免钥匙串重复条目）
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
            "写入系统钥匙串失败".into()
        } else {
            stderr
        });
    }
    Ok(())
}

/// 从系统钥匙串删除该 (protocol, host, username) 的已存密码
pub fn delete_password(protocol: &str, host: &str, username: &str) -> Result<(), String> {
    let proto = validate_protocol(protocol)?;
    let host = clean_host(host)?;
    let user = validate_field("用户名", username)?;
    let payload = format!("protocol={}\nhost={}\nusername={}\n\n", proto, host, user);
    let (ok, _, stderr) = run_helper(&helper_cmd("erase"), &payload)?;
    if !ok {
        return Err(if stderr.is_empty() {
            "清除钥匙串记录失败".into()
        } else {
            stderr
        });
    }
    Ok(())
}
