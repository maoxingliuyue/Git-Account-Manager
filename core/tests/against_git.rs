//! 对照测试：把配置写进**临时 HOME**（绝不碰用户真实配置、绝不连外网/内网），
//! 用真实 `git` 和 `ssh -G` 读回结果，与 Resolver 逐条比对。

use gam_core::*;
use std::path::{Path, PathBuf};

fn tmp_home(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("gam-x-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn git_at(home: &Path, dir: &Path, args: &[&str]) -> (bool, String) {
    let mut cmd = gam_core::platform::silent_command("git");
    gam_core::platform::apply_home_env(&mut cmd, home);
    let out = cmd
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("GIT_CONFIG_SYSTEM")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git 可执行文件不可用");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
    )
}

fn init_repo(home: &Path, p: &Path) {
    std::fs::create_dir_all(p).unwrap();
    git_at(home, p, &["init", "-q"]);
}

fn ssh_cred(host: &str, key: &str, port: Option<u16>) -> Credential {
    Credential {
        auth: AuthKind::Ssh,
        host: host.into(),
        key_path: key.into(),
        alias: String::new(),
        port,
        ssh_user: None,
        username: String::new(),
    }
}

fn http_cred(auth: AuthKind, host: &str, username: &str) -> Credential {
    Credential {
        auth,
        host: host.into(),
        key_path: String::new(),
        alias: String::new(),
        port: None,
        ssh_user: None,
        username: username.into(),
    }
}

/// 验证：即使在 macOS `/var` → `/private/var` 软链接路径下，
/// 嵌套规则的 user.email、core.sshCommand、commit.gpgsign、credential.<url>.username
/// 全部与真实 `git` 和 `ssh -G` 100% 一致！
#[test]
fn resolver_matches_real_git_including_symlinks_https_ssh_and_gpg() {
    // 故意保留未 canonicalize 的 /var/folders/... 路径，验证软链接处理
    let home = tmp_home("main");

    let work_api = home.join("work/api");
    let work_legacy = home.join("work/legacy");
    let gitee = home.join("code/gitee/gvp");
    let gh_by_url = home.join("misc/github-proj");
    let other = home.join("scratch/other");
    for r in [&work_api, &work_legacy, &gitee, &gh_by_url, &other] {
        init_repo(&home, r);
    }
    git_at(
        &home,
        &gh_by_url,
        &["remote", "add", "origin", "https://github.com/lun-gh/my-app.git"],
    );

    // 放一个旧 ~/.ssh/config 模拟用户原有配置，确认不会串味
    std::fs::create_dir_all(home.join(".ssh")).unwrap();
    std::fs::write(
        home.join(".ssh/config"),
        "Host github.com\n\tIdentityFile /tmp/old_leaked_key\nHost bastion.local\n\tPort 2222\n",
    )
    .unwrap();

    let mut store = Store::default();
    // 默认身份：公司（HTTP 账号密码 + 自己的 SSH key）
    store.profiles.push(Profile {
        id: "company".into(),
        label: "公司".into(),
        platform: Platform::Bitbucket,
        user_name: "Zhang Work".into(),
        user_email: "zhang@company.example".into(),
        credentials: vec![
            http_cred(AuthKind::Http, "git.company.invalid:7990", "zhang_work"),
            http_cred(AuthKind::Https, "github.com", "zhang_company_gh"),
            ssh_cred("github.com", "/tmp/key_company", None),
        ],
        gpg_key_id: Some("GPG_WORK_KEY".into()),
        signing: true,
        color: "#d9532f".into(),
        is_default: true,
    });
    // 个人身份：同时挂 GitHub HTTPS + Gitee HTTPS + GitHub SSH（不开启 GPG）
    store.profiles.push(Profile {
        id: "personal".into(),
        label: "个人".into(),
        platform: Platform::Github,
        user_name: "Lun Personal".into(),
        user_email: "lun@personal.dev".into(),
        credentials: vec![
            http_cred(AuthKind::Https, "github.com", "lun_gh"),
            http_cred(AuthKind::Https, "gitee.com", "lun_gitee"),
            ssh_cred("github.com", "/tmp/key_personal", None),
        ],
        gpg_key_id: None,
        signing: false,
        color: "#0f766e".into(),
        is_default: false,
    });
    // Gitee 专用身份（纯 HTTPS，无 SSH 凭据）
    store.profiles.push(Profile {
        id: "gitee".into(),
        label: "Gitee".into(),
        platform: Platform::Gitee,
        user_name: "Lun Gitee".into(),
        user_email: "lun@foxmail.com".into(),
        credentials: vec![http_cred(AuthKind::Https, "gitee.com", "lun_gitee_only")],
        gpg_key_id: None,
        signing: false,
        color: "#2563eb".into(),
        is_default: false,
    });

    store.rules = vec![
        // 最高优先级：~/work/legacy 单仓库覆盖成 personal（压过 ~/work/ 的 company）
        Rule {
            id: "pin".into(),
            profile_id: "personal".into(),
            kind: RuleKind::RepoPin,
            pattern: work_legacy.display().to_string(),
            enabled: true,
        },
        // 目录规则：~/work/ → company
        Rule {
            id: "r-work".into(),
            profile_id: "company".into(),
            kind: RuleKind::Dir,
            pattern: format!("{}/", home.join("work").display()),
            enabled: true,
        },
        // URL 规则：任意目录下的 https://github.com/lun-gh/** → personal
        Rule {
            id: "r-gh-url".into(),
            profile_id: "personal".into(),
            kind: RuleKind::Url,
            pattern: "https://github.com/lun-gh/**".into(),
            enabled: true,
        },
        // 目录规则：~/code/gitee/ → gitee
        Rule {
            id: "r-gitee".into(),
            profile_id: "gitee".into(),
            kind: RuleKind::Dir,
            pattern: format!("{}/", home.join("code/gitee").display()),
            enabled: true,
        },
    ];

    let data = home.join(".gam-data");
    Applier::apply(&store, &home, &data).expect("apply 应成功");

    // 1. 核对 user.email 与 Resolver 一致
    let cases = [
        (&work_api, None, "zhang@company.example"),
        (&work_legacy, None, "lun@personal.dev"),
        (&gitee, None, "lun@foxmail.com"),
        (&gh_by_url, Some("https://github.com/lun-gh/my-app.git"), "lun@personal.dev"),
        (&other, None, "zhang@company.example"), // 默认身份
    ];
    for (repo, rem, expect) in cases {
        let (ok, real) = git_at(&home, repo, &["config", "--get", "user.email"]);
        assert!(ok, "git 在 {} 读不到 user.email", repo.display());
        assert_eq!(&real, expect, "git 实际邮箱不符：{}", repo.display());

        let res = Resolver::resolve_with_remote(&store, &repo.display().to_string(), rem);
        assert_eq!(res.user_email, *expect, "Resolver 与 git 分叉：{}", repo.display());
    }

    // 2. 核对嵌套规则下 GPG 不泄漏（company 开启，legacy 覆盖为 personal 必须关闭）
    let (_, gpg_work) = git_at(&home, &work_api, &["config", "--get", "commit.gpgsign"]);
    let (_, gpg_legacy) = git_at(&home, &work_legacy, &["config", "--get", "commit.gpgsign"]);
    assert_eq!(gpg_work, "true");
    assert_eq!(gpg_legacy, "false", "低优先级规则的 gpgsign 不应泄漏到高优先级身份");

    // 3. 核对嵌套规则下 SSH 优先级不再反转（legacy 必须走 personal.sshconfig）
    let (_, ssh_work) = git_at(&home, &work_api, &["config", "--get", "core.sshCommand"]);
    let (_, ssh_legacy) = git_at(&home, &work_legacy, &["config", "--get", "core.sshCommand"]);
    let (_, ssh_gitee) = git_at(&home, &gitee, &["config", "--get", "core.sshCommand"]);
    assert!(ssh_work.contains("company.sshconfig"), "实际: {}", ssh_work);
    assert!(ssh_legacy.contains("personal.sshconfig"), "高优先级应覆盖 sshCommand，实际: {}", ssh_legacy);
    assert_eq!(ssh_gitee, "ssh", "纯 HTTPS 身份应重置 sshCommand 为默认 ssh");

    // 4. 用真实 `ssh -F <personal.sshconfig> -G` 验证：github.com 只用 personal 的 key，绝不回退到 ~/.ssh/config 的旧 key；
    //    同时未托管主机 bastion.local 正常回退读取 ~/.ssh/config（且不会因 UseKeychain 等不认识的选项报错退出）
    let mut ssh_cmd = gam_core::platform::silent_command("ssh");
    gam_core::platform::apply_home_env(&mut ssh_cmd, &home);
    let ssh_g = ssh_cmd
        .args([
            "-F",
            &home.join(".ssh/gam/personal.sshconfig").display().to_string(),
            "-G",
            "github.com",
        ])
        .output()
        .expect("ssh 不可用");
    assert!(
        ssh_g.status.success(),
        "ssh -G github.com 失败: {}",
        String::from_utf8_lossy(&ssh_g.stderr)
    );
    let ssh_g_out = String::from_utf8_lossy(&ssh_g.stdout);
    assert!(ssh_g_out.contains("identityfile /tmp/key_personal"));
    assert!(
        !ssh_g_out.contains("/tmp/old_leaked_key"),
        "绝不能串味到用户原有 ~/.ssh/config 的 github.com 密钥：\n{}",
        ssh_g_out
    );

    let mut ssh_bastion_cmd = gam_core::platform::silent_command("ssh");
    gam_core::platform::apply_home_env(&mut ssh_bastion_cmd, &home);
    let ssh_bastion = ssh_bastion_cmd
        .args([
            "-F",
            &home.join(".ssh/gam/personal.sshconfig").display().to_string(),
            "-G",
            "bastion.local",
        ])
        .output()
        .expect("ssh 不可用");
    assert!(
        ssh_bastion.status.success(),
        "ssh -G bastion.local 失败: {}",
        String::from_utf8_lossy(&ssh_bastion.stderr)
    );
    // OpenSSH 在 Unix 上解析 `~` 使用 getpwuid 而非 $HOME，在 Windows 上则读取 USERPROFILE
    #[cfg(windows)]
    assert!(
        String::from_utf8_lossy(&ssh_bastion.stdout).contains("port 2222"),
        "未托管主机应正常回退读取 ~/.ssh/config"
    );

    // 5. 核对嵌套规则下 HTTPS credential.<url>.username 严格隔离（同域名 github.com 两套账号互不打架）
    let (_, cred_work_gh) = git_at(
        &home,
        &work_api,
        &["config", "--get-urlmatch", "credential.username", "https://github.com/org/r.git"],
    );
    let (_, cred_legacy_gh) = git_at(
        &home,
        &work_legacy,
        &["config", "--get-urlmatch", "credential.username", "https://github.com/org/r.git"],
    );
    let (_, cred_legacy_gitee) = git_at(
        &home,
        &work_legacy,
        &["config", "--get-urlmatch", "credential.username", "https://gitee.com/org/r.git"],
    );
    let (_, cred_default_corp) = git_at(
        &home,
        &other,
        &["config", "--get-urlmatch", "credential.username", "http://git.company.invalid:7990/scm/p/r.git"],
    );
    assert_eq!(cred_work_gh, "zhang_company_gh");
    assert_eq!(cred_legacy_gh, "lun_gh");
    assert_eq!(cred_legacy_gitee, "lun_gitee");
    assert_eq!(cred_default_corp, "zhang_work");

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn clear_local_identity_removes_local_override() {
    let home = tmp_home("local");
    let repo = home.join("my-repo");
    init_repo(&home, &repo);
    git_at(&home, &repo, &["config", "--local", "user.email", "stale@local.dev"]);
    git_at(&home, &repo, &["config", "--local", "user.name", "Stale"]);

    let (ln, le) = gam_core::scan::local_identity(&repo);
    assert_eq!(ln.as_deref(), Some("Stale"));
    assert_eq!(le.as_deref(), Some("stale@local.dev"));

    let cleared = gam_core::scan::clear_local_identity(&repo).unwrap();
    assert_eq!(cleared, 2);

    let (ln2, le2) = gam_core::scan::local_identity(&repo);
    assert!(ln2.is_none() && le2.is_none());

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn outside_content_and_legacy_ssh_cleanup_work() {
    let home = tmp_home("keep");
    let cfg = home.join(".gitconfig");
    let mine = "[alias]\n\tco = checkout\n[color]\n\tui = auto\n";
    std::fs::write(&cfg, mine).unwrap();

    // 模拟旧版 GAM 留下的 ~/.ssh/config 受控区块
    std::fs::create_dir_all(home.join(".ssh")).unwrap();
    let ssh_cfg = home.join(".ssh/config");
    std::fs::write(
        &ssh_cfg,
        "Host my-vps\n\tHostName 10.0.0.1\n\n# >>> git-account-manager (managed) >>>\nHost github-old\n\tHostName github.com\n# <<< git-account-manager (managed) <<<\n",
    )
    .unwrap();

    let mut store = Store::default();
    store.profiles.push(Profile {
        id: "p".into(),
        label: "p".into(),
        platform: Platform::Github,
        user_name: "Lun".into(),
        user_email: "lun@x.dev".into(),
        credentials: vec![],
        gpg_key_id: None,
        signing: false,
        color: "#000".into(),
        is_default: true,
    });

    Applier::apply(&store, &home, &home.join(".data")).unwrap();
    let after = std::fs::read_to_string(&cfg).unwrap();
    assert!(after.contains("[color]") && after.contains("co = checkout"));
    let (ok, val) = git_at(&home, &home, &["config", "--get", "alias.co"]);
    assert!(ok && val == "checkout");

    let ssh_after = std::fs::read_to_string(&ssh_cfg).unwrap();
    assert!(ssh_after.contains("Host my-vps"));
    assert!(!ssh_after.contains("git-account-manager"));

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn ignored_repos_disappear_from_scan_but_keep_files() {
    let home = tmp_home("ignore");
    let root = home.join("code");
    for name in ["keep-me", "ref-only"] {
        let dir = root.join(name);
        std::fs::create_dir_all(dir.join(".git")).unwrap();
    }

    let mut store = Store::default();
    store.settings.scan_roots = vec![root.display().to_string()];

    let before = gam_core::scan::scan(&store);
    assert_eq!(before.len(), 2, "两个目录都应被扫到");

    store
        .ignored_repos
        .push(root.join("ref-only").display().to_string());
    let after = gam_core::scan::scan(&store);
    assert_eq!(after.len(), 1, "移出管理后应只剩一个");
    assert!(after[0].path.ends_with("keep-me"));

    assert!(root.join("ref-only").exists(), "绝不能删除磁盘文件");
    assert!(root.join("ref-only/.git").exists());

    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(windows)]
#[test]
fn windows_spaces_case_insensitive_git_and_ssh_acl_and_wincred() {
    let home = tmp_home("win-full");
    let repo_dir = home.join("My Work").join("Sub Repo");
    init_repo(&home, &repo_dir);

    let mut store = Store::default();
    store.profiles.push(Profile {
        id: "def".into(),
        label: "默认".into(),
        platform: Platform::Generic,
        user_name: "Default User".into(),
        user_email: "def@example.com".into(),
        credentials: vec![],
        gpg_key_id: None,
        signing: false,
        color: "#000".into(),
        is_default: true,
    });
    store.profiles.push(Profile {
        id: "corp".into(),
        label: "公司".into(),
        platform: Platform::Gitlab,
        user_name: "Corp User".into(),
        user_email: "corp@company.example".into(),
        credentials: vec![],
        gpg_key_id: None,
        signing: false,
        color: "#111".into(),
        is_default: false,
    });
    // 故意使用全小写路径 + 反斜杠规则，验证 gitdir/i: 与 Resolver 大小写不敏感匹配
    store.rules.push(Rule {
        id: "r_win".into(),
        profile_id: "corp".into(),
        kind: RuleKind::Dir,
        pattern: home.join("my work").display().to_string().to_lowercase(),
        enabled: true,
    });

    Applier::apply(&store, &home, &home.join(".data")).expect("Windows apply 应成功");
    let (ok, email) = git_at(&home, &repo_dir, &["config", "--get", "user.email"]);
    assert!(ok && email == "corp@company.example", "实际: {:?}", email);
    let res = Resolver::resolve(&store, &repo_dir.display().to_string());
    assert_eq!(res.user_email, "corp@company.example");

    // 验证 SSH 密钥生成 + Windows ACL 过宽检测 + 一键修复
    let info = gam_core::ssh::generate_key(&home, "id_ed25519_wintest", "win@test")
        .expect("生成 SSH 密钥应成功");
    assert!(info.perms_ok, "刚生成的密钥应通过 ACL 权限检查");
    assert!(info.public_key.as_deref().unwrap_or("").starts_with("ssh-ed25519 "));

    // 故意授予 Everyone (S-1-1-0) 只读权限，检测 perms_ok 变为 false，再调用 fix_permission 恢复 true
    let grant = gam_core::platform::silent_command("icacls")
        .arg(&info.path)
        .args(["/grant", "*S-1-1-0:(R)"])
        .output()
        .expect("icacls 应可用");
    assert!(grant.status.success());
    let listed_bad = gam_core::ssh::list_keys(&home);
    let k_bad = listed_bad.iter().find(|k| k.name == "id_ed25519_wintest").unwrap();
    assert!(!k_bad.perms_ok, "授予 Everyone 权限后应检测出 perms_ok == false");

    gam_core::ssh::fix_permission(&info.path).expect("fix_permission 应成功");
    let listed_ok = gam_core::ssh::list_keys(&home);
    let k_ok = listed_ok.iter().find(|k| k.name == "id_ed25519_wintest").unwrap();
    assert!(k_ok.perms_ok, "修复 ACL 后应恢复 perms_ok == true");

    // 验证 Windows 凭据管理器按 (protocol, host, username) 三元组离线读写与隔离（纯假域名，清理干净；跳过无凭据服务的 CI runner）
    if std::env::var("CI").is_err() && gam_core::credential::git_credential_helper().is_some() {
        let host = "gam-unit-test-win.invalid";
        let _ = gam_core::credential::delete_password("https", host, "alice");
        let _ = gam_core::credential::delete_password("https", host, "bob");

        assert!(!gam_core::credential::has_password("https", host, "alice").unwrap());
        gam_core::credential::set_password("https", host, "alice", "secret_a").unwrap();
        assert!(gam_core::credential::has_password("https", host, "alice").unwrap());
        assert!(
            !gam_core::credential::has_password("https", host, "bob").unwrap(),
            "同域名不同用户名必须严格隔离"
        );

        gam_core::credential::set_password("https", host, "bob", "secret_b").unwrap();
        assert!(gam_core::credential::has_password("https", host, "alice").unwrap());
        assert!(gam_core::credential::has_password("https", host, "bob").unwrap());

        gam_core::credential::delete_password("https", host, "alice").unwrap();
        assert!(!gam_core::credential::has_password("https", host, "alice").unwrap());
        assert!(gam_core::credential::has_password("https", host, "bob").unwrap());

        gam_core::credential::delete_password("https", host, "bob").unwrap();
        assert!(!gam_core::credential::has_password("https", host, "bob").unwrap());
    }

    let _ = std::fs::remove_dir_all(&home);
}
