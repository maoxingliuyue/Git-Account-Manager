use gam_core::apply::{Applier, ApplyPlan};
use gam_core::renderer::Renderer;
use gam_core::ssh::KeyInfo;
use gam_core::store::{bootstrap, StoreFile};
use gam_core::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

struct AppState {
    store: Mutex<Store>,
    file: StoreFile,
    home: PathBuf,
    data_dir: PathBuf,
}

#[derive(Serialize)]
struct Snapshot {
    store: Store,
    platform: String,
    home: String,
    data_dir: String,
    git_version: String,
    hasconfig: bool,
    credential_helper: Option<String>,
    gitconfig_path: String,
    ssh_gam_dir: String,
    pending_count: usize,
    conflicts: Vec<String>,
}

#[derive(Serialize)]
struct ProfilePreview {
    gitconfig: String,
    ssh_config: Option<String>,
}

#[derive(Serialize)]
struct FixResult {
    store: Store,
    cleared_local: usize,
    applied_files: usize,
}

#[derive(Deserialize)]
struct BatchFixItem {
    path: String,
    profile_id: String,
}

fn save(state: &AppState, store: &Store) -> Result<(), String> {
    state.file.save(store)
}

// ---------------- 基础 ----------------

#[tauri::command]
fn snapshot(state: tauri::State<AppState>) -> Snapshot {
    let store = state.store.lock().unwrap().clone();
    let plan = Applier::plan(&store, &state.home);
    Snapshot {
        store,
        platform: gam_core::platform::os_name().to_string(),
        home: state.home.display().to_string(),
        data_dir: state.data_dir.display().to_string(),
        git_version: scan::git_version(),
        hasconfig: scan::hasconfig_supported(),
        credential_helper: gam_core::credential::git_credential_helper(),
        gitconfig_path: state.home.join(".gitconfig").display().to_string(),
        ssh_gam_dir: state.home.join(".ssh").join("gam").display().to_string(),
        pending_count: plan.changes.len(),
        conflicts: plan.conflicts,
    }
}

#[tauri::command]
fn set_window_theme(window: tauri::WebviewWindow, mode: String) -> Result<(), String> {
    let theme = match mode.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(theme).map_err(|e| e.to_string())
}

// ---------------- 身份 ----------------

#[tauri::command]
fn save_profile(state: tauri::State<AppState>, mut profile: Profile) -> Result<Store, String> {
    if profile.label.trim().is_empty()
        || profile.user_name.trim().is_empty()
        || !profile.user_email.contains('@')
    {
        return Err("请填写完整的显示名、user.name 和有效邮箱".into());
    }
    let mut s = state.store.lock().unwrap();
    if profile.id.trim().is_empty() {
        profile.id = scan::next_id("p");
    }
    if profile.is_default {
        for p in &mut s.profiles {
            p.is_default = p.id == profile.id;
        }
    }
    match s.profiles.iter_mut().find(|p| p.id == profile.id) {
        Some(existing) => *existing = profile,
        None => {
            if s.profiles.is_empty() {
                profile.is_default = true;
            }
            s.profiles.push(profile);
        }
    }
    if s.default_profile().is_none() {
        if let Some(first) = s.profiles.first_mut() {
            first.is_default = true;
        }
    }
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn duplicate_profile(state: tauri::State<AppState>, id: String) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    let Some(orig) = s.profile(&id).cloned() else {
        return Err("身份不存在".into());
    };
    let mut copy = orig;
    copy.id = scan::next_id("p");
    copy.label = format!("{} (副本)", copy.label);
    copy.is_default = false;
    s.profiles.push(copy);
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn delete_profile(state: tauri::State<AppState>, id: String) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    if let Some(r) = s.rules.iter().find(|r| r.profile_id == id) {
        return Err(format!(
            "该身份仍被 {} 条规则引用（例：{}），请先修改或删除这些规则",
            s.rules.iter().filter(|x| x.profile_id == id).count(),
            r.pattern
        ));
    }
    s.profiles.retain(|p| p.id != id);
    if s.default_profile().is_none() {
        if let Some(first) = s.profiles.first_mut() {
            first.is_default = true;
        }
    }
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn set_default(state: tauri::State<AppState>, id: String) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    s.set_default(&id);
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn profile_preview(state: tauri::State<AppState>, id: String) -> Result<ProfilePreview, String> {
    let s = state.store.lock().unwrap();
    let Some(p) = s.profile(&id) else {
        return Err("身份不存在".into());
    };
    Ok(ProfilePreview {
        gitconfig: Renderer::profile_fragment(p),
        ssh_config: Renderer::profile_ssh_config(p, Some(&state.home)),
    })
}

// ---------------- 规则 ----------------

#[tauri::command]
fn save_rule(state: tauri::State<AppState>, mut rule: Rule) -> Result<Store, String> {
    if rule.pattern.trim().is_empty() {
        return Err("匹配条件不能为空".into());
    }
    let mut s = state.store.lock().unwrap();
    if s.profile(&rule.profile_id).is_none() {
        return Err("请选择有效的目标身份".into());
    }
    if rule.id.trim().is_empty() {
        rule.id = scan::next_id("r");
    }
    match s.rules.iter_mut().find(|r| r.id == rule.id) {
        Some(existing) => *existing = rule,
        None => {
            s.rules.insert(0, rule);
        }
    }
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn delete_rule(state: tauri::State<AppState>, id: String) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    s.rules.retain(|r| r.id != id);
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn reorder_rules(state: tauri::State<AppState>, ids: Vec<String>) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    let mut ordered: Vec<Rule> = vec![];
    for id in &ids {
        if let Some(r) = s.rules.iter().find(|x| &x.id == id) {
            ordered.push(r.clone());
        }
    }
    for r in s.rules.iter() {
        if !ids.contains(&r.id) {
            ordered.push(r.clone());
        }
    }
    s.rules = ordered;
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn toggle_rule(state: tauri::State<AppState>, id: String, enabled: bool) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    if let Some(r) = s.rules.iter_mut().find(|r| r.id == id) {
        r.enabled = enabled;
    }
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn update_settings(state: tauri::State<AppState>, mut settings: Settings) -> Result<Store, String> {
    // 扫描根目录去重、去空
    let mut uniq: Vec<String> = Vec::new();
    for r in settings.scan_roots {
        let t = r.trim().to_string();
        if !t.is_empty() && !uniq.iter().any(|x| x == &t) {
            uniq.push(t);
        }
    }
    settings.scan_roots = uniq;

    let mut s = state.store.lock().unwrap();
    s.settings = settings;
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

// ---------------- 解析 / 体检 ----------------

#[tauri::command]
fn resolve(state: tauri::State<AppState>, input: String) -> Resolution {
    let s = state.store.lock().unwrap();
    Resolver::resolve_inspect(&s, &input)
}

#[tauri::command]
async fn scan_repos(state: tauri::State<'_, AppState>) -> Result<Vec<RepoEntry>, String> {
    let store = state.store.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || scan::scan(&store))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn repo_detail(state: tauri::State<AppState>, path: String) -> RepoEntry {
    let s = state.store.lock().unwrap();
    let expanded = gam_core::resolver::expand_home(&path);
    scan::repo_entry(&s, std::path::Path::new(&expanded))
}

#[tauri::command]
fn fix_repo(
    state: tauri::State<AppState>,
    path: String,
    profile_id: String,
    clear_local: Option<bool>,
    apply_now: Option<bool>,
) -> Result<FixResult, String> {
    let expanded = gam_core::resolver::expand_home(&path);
    let mut cleared_local = 0;
    if clear_local.unwrap_or(true) {
        cleared_local = scan::clear_local_identity(std::path::Path::new(&expanded)).unwrap_or(0);
    }
    let out = {
        let mut s = state.store.lock().unwrap();
        scan::pin(&mut s, &expanded, &profile_id);
        let cloned = s.clone();
        save(&state, &cloned)?;
        cloned
    };
    let applied_files = if apply_now.unwrap_or(true) {
        Applier::apply(&out, &state.home, &state.data_dir)?.changes.len()
    } else {
        0
    };
    Ok(FixResult {
        store: out,
        cleared_local,
        applied_files,
    })
}

#[tauri::command]
fn batch_fix_repos(
    state: tauri::State<AppState>,
    items: Vec<BatchFixItem>,
    clear_local: Option<bool>,
    apply_now: Option<bool>,
) -> Result<FixResult, String> {
    let mut cleared_local = 0;
    let should_clear = clear_local.unwrap_or(true);
    let out = {
        let mut s = state.store.lock().unwrap();
        for item in &items {
            let expanded = gam_core::resolver::expand_home(&item.path);
            if should_clear {
                cleared_local +=
                    scan::clear_local_identity(std::path::Path::new(&expanded)).unwrap_or(0);
            }
            if !item.profile_id.is_empty() && s.profile(&item.profile_id).is_some() {
                scan::pin(&mut s, &expanded, &item.profile_id);
            }
        }
        let cloned = s.clone();
        save(&state, &cloned)?;
        cloned
    };
    let applied_files = if apply_now.unwrap_or(true) {
        Applier::apply(&out, &state.home, &state.data_dir)?.changes.len()
    } else {
        0
    };
    Ok(FixResult {
        store: out,
        cleared_local,
        applied_files,
    })
}

#[tauri::command]
fn clear_local_identity(path: String) -> Result<usize, String> {
    let expanded = gam_core::resolver::expand_home(&path);
    scan::clear_local_identity(std::path::Path::new(&expanded))
}

// ---------------- 标签 ----------------

#[tauri::command]
fn save_tag(state: tauri::State<AppState>, mut tag: Tag) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    if tag.id.trim().is_empty() {
        tag.id = scan::next_id("t");
    }
    match s.tags.iter_mut().find(|t| t.id == tag.id) {
        Some(existing) => *existing = tag,
        None => s.tags.push(tag),
    }
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn delete_tag(state: tauri::State<AppState>, id: String) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    s.tags.retain(|t| t.id != id);
    s.repo_tags.retain(|_, v| v != &id);
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn set_repo_tag(
    state: tauri::State<AppState>,
    path: String,
    tag_id: Option<String>,
) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    let key = scan::norm_path(&path);
    // 清除可能因大小写或斜杠风格差异残留的同路径旧键
    s.repo_tags
        .retain(|k, _| !gam_core::platform::path_eq(&scan::norm_path(k), &key));
    match tag_id {
        Some(id) if !id.trim().is_empty() => {
            s.repo_tags.insert(key, id);
        }
        _ => {}
    }
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

// ---------------- 移出管理 ----------------

#[tauri::command]
fn ignore_repo(state: tauri::State<AppState>, path: String) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    let key = scan::norm_path(&path);
    if !s
        .ignored_repos
        .iter()
        .any(|p| gam_core::platform::path_eq(&scan::norm_path(p), &key))
    {
        s.ignored_repos.push(key);
    }
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[tauri::command]
fn unignore_repo(state: tauri::State<AppState>, path: String) -> Result<Store, String> {
    let mut s = state.store.lock().unwrap();
    let key = scan::norm_path(&path);
    s.ignored_repos
        .retain(|p| !gam_core::platform::path_eq(&scan::norm_path(p), &key));
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

// ---------------- 配置应用 ----------------

#[tauri::command]
fn preview(state: tauri::State<AppState>) -> ApplyPlan {
    let s = state.store.lock().unwrap();
    Applier::plan(&s, &state.home)
}

#[tauri::command]
fn apply_config(state: tauri::State<AppState>) -> Result<ApplyPlan, String> {
    let s = state.store.lock().unwrap().clone();
    Applier::apply(&s, &state.home, &state.data_dir)
}

#[tauri::command]
fn rollback(state: tauri::State<AppState>, backup: String) -> Result<usize, String> {
    Applier::rollback_by_id(&state.data_dir, &backup)
}

#[tauri::command]
fn list_backups(state: tauri::State<AppState>) -> Vec<String> {
    Applier::backups(&state.data_dir)
}

// ---------------- SSH & 钥匙串 ----------------

#[tauri::command]
fn list_keys(state: tauri::State<AppState>) -> Vec<KeyInfo> {
    gam_core::ssh::list_keys(&state.home)
}

#[tauri::command]
async fn test_ssh_key(
    host: String,
    key_path: String,
    port: Option<u16>,
    ssh_user: Option<String>,
) -> Result<(bool, String), String> {
    tauri::async_runtime::spawn_blocking(move || {
        gam_core::ssh::test_key_direct(&host, &key_path, port, ssh_user.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn generate_ssh_key(
    state: tauri::State<AppState>,
    filename: String,
    comment: String,
) -> Result<KeyInfo, String> {
    gam_core::ssh::generate_key(&state.home, &filename, &comment)
}

#[tauri::command]
fn fix_key_permission(path: String) -> Result<(), String> {
    gam_core::ssh::fix_permission(&path)
}

#[tauri::command]
async fn check_keychain_password(
    protocol: String,
    host: String,
    username: String,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        gam_core::credential::has_password(&protocol, &host, &username)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_keychain_password(
    protocol: String,
    host: String,
    username: String,
    password: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        gam_core::credential::set_password(&protocol, &host, &username, &password)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn delete_keychain_password(
    protocol: String,
    host: String,
    username: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        gam_core::credential::delete_password(&protocol, &host, &username)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------- 导入导出 ----------------

#[tauri::command]
fn store_json(state: tauri::State<AppState>) -> String {
    let s = state.store.lock().unwrap();
    serde_json::to_string_pretty(&*s).unwrap_or_default()
}

#[tauri::command]
fn import_json(state: tauri::State<AppState>, json: String) -> Result<Store, String> {
    let mut parsed: Store =
        serde_json::from_str(&json).map_err(|e| format!("JSON 解析失败: {}", e))?;
    if !parsed.profiles.is_empty() && parsed.default_profile().is_none() {
        parsed.profiles[0].is_default = true;
    }
    let mut s = state.store.lock().unwrap();
    *s = parsed;
    let out = s.clone();
    save(&state, &out)?;
    Ok(out)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir().unwrap_or_else(|_| PathBuf::from("."));
            std::fs::create_dir_all(&data_dir).ok();
            // 与 Git for Windows 保持一致：若用户显式设置了 HOME 且目录存在，优先使用 HOME，否则用系统 home_dir
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty() && p.is_dir())
                .or_else(|| app.path().home_dir().ok())
                .unwrap_or_else(|| PathBuf::from("."));
            let file = StoreFile::new(&data_dir);

            let store = if file.path().exists() {
                file.load()
            } else {
                let s = bootstrap(&home);
                let _ = file.save(&s);
                s
            };

            app.manage(AppState {
                store: Mutex::new(store),
                file,
                home,
                data_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            set_window_theme,
            save_profile,
            duplicate_profile,
            delete_profile,
            set_default,
            profile_preview,
            save_rule,
            delete_rule,
            reorder_rules,
            toggle_rule,
            update_settings,
            save_tag,
            delete_tag,
            set_repo_tag,
            ignore_repo,
            unignore_repo,
            resolve,
            scan_repos,
            repo_detail,
            fix_repo,
            batch_fix_repos,
            clear_local_identity,
            preview,
            apply_config,
            rollback,
            list_backups,
            list_keys,
            test_ssh_key,
            generate_ssh_key,
            fix_key_permission,
            check_keychain_password,
            save_keychain_password,
            delete_keychain_password,
            store_json,
            import_json
        ])
        .run(tauri::generate_context!())
        .expect("error while running Git Account Manager");
}
