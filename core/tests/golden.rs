//! 黄金用例：解析器 / 生成器 / 写盘的行为契约。
//! 任何一条挂掉，都意味着"App 显示的身份"和"git 实际用的身份"开始分叉。

use gam_core::*;

fn ssh_cred(host: &str, key: &str, alias: &str) -> Credential {
    Credential {
        auth: AuthKind::Ssh,
        host: host.into(),
        key_path: key.into(),
        alias: alias.into(),
        port: None,
        ssh_user: None,
        username: String::new(),
    }
}

fn https_cred(host: &str, username: &str) -> Credential {
    Credential {
        auth: AuthKind::Https,
        host: host.into(),
        key_path: String::new(),
        alias: String::new(),
        port: None,
        ssh_user: None,
        username: username.into(),
    }
}

fn profile(id: &str, email: &str, is_default: bool) -> Profile {
    Profile {
        id: id.into(),
        label: id.into(),
        platform: Platform::Github,
        user_name: "Lun".into(),
        user_email: email.into(),
        credentials: vec![ssh_cred("github.com", "~/.ssh/id_work", &format!("github-{}", id))],
        gpg_key_id: None,
        signing: false,
        color: "#d9532f".into(),
        is_default,
    }
}

fn rule(id: &str, pid: &str, kind: RuleKind, pattern: &str) -> Rule {
    Rule {
        id: id.into(),
        profile_id: pid.into(),
        kind,
        pattern: pattern.into(),
        enabled: true,
    }
}

fn store() -> Store {
    let mut s = Store::default();
    s.profiles.push(profile("personal", "lun@personal.dev", true));
    s.profiles.push(profile("acme", "lun@acme.com", false));
    s.profiles.push(profile("gitee", "lun@foxmail.com", false));
    s.rules = vec![
        rule("r1", "acme", RuleKind::Dir, "/Users/lun/work/"),
        rule("r2", "gitee", RuleKind::Dir, "/Users/lun/code/gitee/"),
        rule("r3", "acme", RuleKind::Url, "git@github.com:acme-corp/**"),
        rule("r4", "personal", RuleKind::Dir, "/Users/lun/code/"),
    ];
    s
}

#[test]
fn dir_rule_beats_default() {
    let s = store();
    let r = Resolver::resolve(&s, "/Users/lun/work/api");
    assert_eq!(r.user_email, "lun@acme.com");
    assert!(!r.is_default);
    assert_eq!(r.winner_rule_id.as_deref(), Some("r1"));
}

#[test]
fn default_when_nothing_matches() {
    let s = store();
    let r = Resolver::resolve(&s, "/tmp/scratch/repo");
    assert_eq!(r.user_email, "lun@personal.dev");
    assert!(r.is_default);
    assert!(r.source_chain.iter().any(|c| c.contains("默认")));
}

#[test]
fn pin_beats_everything() {
    let mut s = store();
    s.rules
        .insert(0, rule("pin", "personal", RuleKind::RepoPin, "/Users/lun/work/legacy"));
    let r = Resolver::resolve(&s, "/Users/lun/work/legacy");
    assert_eq!(r.user_email, "lun@personal.dev");
    assert_eq!(r.winner_rule_id.as_deref(), Some("pin"));
    let other = Resolver::resolve(&s, "/Users/lun/work/api");
    assert_eq!(other.user_email, "lun@acme.com");
}

#[test]
fn higher_priority_shadows_lower() {
    let s = store();
    let r = Resolver::resolve(&s, "/Users/lun/code/gitee/gvp");
    assert_eq!(r.user_email, "lun@foxmail.com");
    let shadowed = r.matches.iter().find(|m| m.rule_id == "r4").unwrap();
    assert!(!shadowed.hit);
    assert!(shadowed.reason.contains("覆盖"));
}

#[test]
fn url_rule_matches_remote() {
    let s = store();
    let r = Resolver::resolve_with_remote(
        &s,
        "/tmp/random/place",
        Some("git@github.com:acme-corp/thing.git"),
    );
    assert_eq!(r.user_email, "lun@acme.com");
    assert_eq!(r.winner_rule_id.as_deref(), Some("r3"));
}

#[test]
fn glob_semantics() {
    use gam_core::resolver::glob_match;
    assert!(glob_match(
        "git@github.com:acme-corp/**",
        "git@github.com:acme-corp/a/b.git"
    ));
    assert!(!glob_match(
        "git@github.com:acme-corp/*",
        "git@github.com:acme-corp/a/b.git"
    ));
    assert!(glob_match(
        "git@github.com:acme-corp/*",
        "git@github.com:acme-corp/a.git"
    ));
    assert!(!glob_match(
        "git@github.com:acme-corp/**",
        "git@github.com:other/a.git"
    ));
    assert!(glob_match("git@*:acme/**", "git@github.com:acme/x.git"));
    assert!(!glob_match("git@*/acme/**", "git@github.com:acme/x.git"));
    assert!(glob_match("https://github.com/**", "https://github.com/lun/app.git"));
}

#[test]
fn url_parsing_handles_ports_and_custom_users() {
    use gam_core::resolver::{url_host, url_host_with_port, url_protocol};
    assert_eq!(
        url_host("ssh://git@bitbucket.example.com:7999/proj/app.git").as_deref(),
        Some("bitbucket.example.com")
    );
    assert_eq!(
        url_host_with_port("http://bitbucket.example.com:7990/scm/p/r.git").as_deref(),
        Some("bitbucket.example.com:7990")
    );
    assert_eq!(
        url_protocol("http://bitbucket.example.com:7990/scm/p/r.git"),
        Some("http")
    );
    assert_eq!(url_protocol("https://github.com/a/b.git"), Some("https"));
    assert_eq!(url_protocol("deploy@gitlab.example.com:a/b.git"), Some("ssh"));
    assert_eq!(
        url_host("deploy@gitlab.example.com:a/b.git").as_deref(),
        Some("gitlab.example.com")
    );
}

#[test]
fn renderer_writes_rules_in_reverse_order_and_includes_default() {
    let s = store();
    let block = Renderer::managed_block(&s);
    let pfx = gam_core::platform::gitdir_prefix();
    assert!(block.contains("[include]\n\tpath = ~/.gitconfig.d/personal.gitconfig"));
    let pos = |needle: &str| block.find(needle).expect(needle);
    let code_pat = format!("{}/Users/lun/code/", pfx);
    let gitee_pat = format!("{}/Users/lun/code/gitee/", pfx);
    let work_pat = format!("{}/Users/lun/work/", pfx);
    assert!(pos("[include]") < pos(&code_pat));
    assert!(pos(&code_pat) < pos("hasconfig:remote.*.url:git@github.com:acme-corp/**"));
    assert!(pos("hasconfig:remote.*.url:git@github.com:acme-corp/**") < pos(&gitee_pat));
    assert!(pos(&gitee_pat) < pos(&work_pat));
}

#[test]
fn renderer_emits_https_credentials_and_ssh_command() {
    let mut p = profile("multi", "lun@dev.io", false);
    p.credentials = vec![
        https_cred("github.com", "lun-gh"),
        https_cred("gitee.com", "lun-gitee"),
        ssh_cred("gitlab.com", "~/.ssh/id_ed25519_gl", ""),
    ];
    let frag = Renderer::profile_fragment(&p);
    assert!(frag.contains("[credential \"https://github.com\"]\n\tusername = lun-gh"));
    assert!(frag.contains("[credential \"https://gitee.com\"]\n\tusername = lun-gitee"));
    assert!(frag.contains("sshCommand = ssh -F \\\"$HOME/.ssh/gam/multi.sshconfig\\\""));
    assert!(frag.contains("gpgsign = false"));

    let ssh_cfg = Renderer::profile_ssh_config(&p, None).expect("应生成 sshconfig");
    assert!(ssh_cfg.contains("Host gitlab.com"));
    assert!(ssh_cfg.contains("IdentitiesOnly yes"));
    assert!(ssh_cfg.contains("Match !host gitlab.com\n\tInclude ~/.ssh/config"));
}

#[test]
fn splice_preserves_outside_content_and_is_idempotent() {
    let original = "# 我自己的注释\n[alias]\n\tco = checkout\n";
    let s = store();
    let once = Renderer::splice_gitconfig(original, &s);
    assert!(once.contains("[alias]"));
    let twice = Renderer::splice_gitconfig(&once, &s);
    assert_eq!(once, twice);
    assert_eq!(twice.matches(">>> git-account-manager").count(), 1);
}

#[test]
fn apply_is_idempotent_and_rollback_by_id_restores_bytes() {
    let home = std::env::temp_dir().join(format!("gam-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let data = home.join(".gam-data");
    std::fs::create_dir_all(&home).unwrap();
    let cfg = home.join(".gitconfig");
    std::fs::write(&cfg, "[alias]\n\tco = checkout\n").unwrap();

    let s = store();
    let plan = Applier::apply(&s, &home, &data).unwrap();
    assert!(!plan.changes.is_empty());
    let after = std::fs::read_to_string(&cfg).unwrap();
    assert!(after.contains("includeIf"));
    assert!(after.contains("[alias]"));

    // 关键修复验证：应用后立刻再 plan，应该 0 个变更（不再永远显示 1 个文件）
    let second_plan = Applier::plan(&s, &home);
    assert!(
        second_plan.changes.is_empty(),
        "应用后再次 plan 应无改动，实际: {:?}",
        second_plan.changes.iter().map(|c| &c.label).collect::<Vec<_>>()
    );

    // 关键修复验证：通过 backups() 返回的 ID 调 rollback_by_id 必须成功还原
    let ids = Applier::backups(&data);
    assert_eq!(ids.len(), 1);
    Applier::rollback_by_id(&data, &ids[0]).unwrap();
    assert_eq!(
        std::fs::read_to_string(&cfg).unwrap(),
        "[alias]\n\tco = checkout\n"
    );
    assert!(!home.join(".gitconfig.d/acme.gitconfig").exists());
    assert!(!home.join(".ssh/gam/acme.sshconfig").exists());

    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn judge_detects_all_states_and_protocol_mismatch() {
    let mut s = store();
    // personal 只有 SSH key，没有 HTTPS 凭据
    let j = |p: &str, r: Option<&str>, e: Option<&str>| Resolver::judge(&s, p, r, e).1;

    assert_eq!(
        j("/Users/lun/work/legacy", Some("git@github.com:acme/x.git"), Some("lun@personal.dev")),
        RepoStatus::Mismatch
    );
    assert_eq!(
        j("/Users/lun/work/x", Some("git@github.com:acme/x.git"), Some("dev@example.com")),
        RepoStatus::Unclaimed
    );
    assert_eq!(
        j("/Users/lun/work/x", Some("git@github.com:acme/x.git"), Some("lun@acme.com")),
        RepoStatus::Ok
    );
    assert_eq!(j("/tmp/x", None, Some("lun@personal.dev")), RepoStatus::NoRemote);
    assert_eq!(
        j("/tmp/x", Some("git@github.com:a/b.git"), Some("lun@personal.dev")),
        RepoStatus::Unbound
    );
    // 无 remote 但命中目录规则且邮箱不符 → 仍应报 Mismatch
    assert_eq!(
        j("/Users/lun/work/local-only", None, Some("lun@personal.dev")),
        RepoStatus::Mismatch
    );

    // 协议不匹配告警：HTTPS 仓库命中仅配了 SSH 的身份
    let res_https = Resolver::resolve_with_remote(
        &s,
        "/Users/lun/work/api",
        Some("https://github.com/acme/api.git"),
    );
    assert!(
        res_https.protocol_mismatch.is_some(),
        "HTTPS 仓库命中纯 SSH 身份应产生告警"
    );

    // 给 acme 加上 HTTPS 凭据后告警消失且拿到对应用户名
    s.profiles[1].credentials.push(https_cred("github.com", "acme-bot"));
    let res_https_ok = Resolver::resolve_with_remote(
        &s,
        "/Users/lun/work/api",
        Some("https://github.com/acme/api.git"),
    );
    assert!(res_https_ok.protocol_mismatch.is_none());
    assert_eq!(res_https_ok.http_username.as_deref(), Some("acme-bot"));
    assert_eq!(res_https_ok.auth_kind, Some(AuthKind::Https));
}

#[test]
fn legacy_v01_store_json_without_auth_fields_still_loads() {
    let legacy = r#"{
      "version": 1,
      "profiles": [{
        "id": "p_1",
        "label": "旧身份",
        "platform": "github",
        "user_name": "Lun",
        "user_email": "lun@x.dev",
        "credentials": [{"host":"github.com","key_path":"~/.ssh/id_rsa","alias":"gh-old"}]
      }],
      "rules": [],
      "repo_tags": {"/a/b": ["t_work", "t_oss"], "/c": []}
    }"#;
    let s: Store = serde_json::from_str(legacy).unwrap();
    assert_eq!(s.profiles.len(), 1);
    assert_eq!(s.profiles[0].credentials[0].auth, AuthKind::Ssh);
    assert_eq!(s.profiles[0].credentials[0].username, "");
    assert_eq!(s.repo_tags["/a/b"], "t_work");
    assert!(!s.repo_tags.contains_key("/c"));
}

#[test]
fn tags_roundtrip_and_never_affect_resolution() {
    let mut s = store();
    s.tags.push(Tag {
        id: "t_work".into(),
        label: "工作".into(),
        color: "#d9532f".into(),
    });
    s.repo_tags.insert("/Users/lun/work/api".into(), "t_work".into());

    let json = serde_json::to_string(&s).unwrap();
    let back: Store = serde_json::from_str(&json).unwrap();
    assert_eq!(back.tags[0].label, "工作");
    assert_eq!(back.repo_tags["/Users/lun/work/api"], "t_work");

    let r1 = Resolver::resolve(&s, "/Users/lun/work/api");
    s.repo_tags.clear();
    let r2 = Resolver::resolve(&s, "/Users/lun/work/api");
    assert_eq!(r1.user_email, r2.user_email);
    assert_eq!(r1.winner_rule_id, r2.winner_rule_id);
}

#[test]
fn crlf_gitconfig_splice_is_idempotent() {
    let original = "[alias]\r\n\tco = checkout\r\n";
    let s = store();
    let once = Renderer::splice_gitconfig(original, &s);
    assert!(once.contains("co = checkout"));
    let twice = Renderer::splice_gitconfig(&once, &s);
    assert_eq!(once, twice);
}

#[cfg(windows)]
#[test]
fn windows_paths_backslashes_case_insensitive_and_ssh_config() {
    let mut s = Store::default();
    let mut work = profile("work", "dev@work.example", false);
    work.credentials = vec![ssh_cred("github.com", r"D:\Keys\id_ed25519_work", "")];
    s.profiles.push(profile("personal", "me@home.dev", true));
    s.profiles.push(work);
    s.rules = vec![
        rule("pin", "personal", RuleKind::RepoPin, r"D:\Work\OpenSource\"),
        rule("dir", "work", RuleKind::Dir, r"D:\Work\"),
    ];

    // 大小写与斜杠混用都应命中
    let r1 = Resolver::resolve(&s, r"d:/work/api-service");
    assert_eq!(r1.user_email, "dev@work.example");
    assert_eq!(r1.winner_rule_id.as_deref(), Some("dir"));

    let r2 = Resolver::resolve(&s, r"d:\work\opensource");
    assert_eq!(r2.user_email, "me@home.dev");
    assert_eq!(r2.winner_rule_id.as_deref(), Some("pin"));

    // 生成的配置必须用 gitdir/i: 和正斜杠
    let block = Renderer::managed_block(&s);
    assert!(block.contains("gitdir/i:D:/Work/"), "block:\n{}", block);
    assert!(block.contains("gitdir/i:D:/Work/OpenSource/"), "block:\n{}", block);

    // Windows 下 sshconfig 不得输出 macOS 专属 UseKeychain，且 IdentityFile 用正斜杠
    let ssh_cfg = Renderer::profile_ssh_config(&s.profiles[1], None).unwrap();
    assert!(!ssh_cfg.contains("UseKeychain"), "Windows 不应输出 UseKeychain:\n{}", ssh_cfg);
    assert!(
        ssh_cfg.contains(r#"IdentityFile "D:/Keys/id_ed25519_work""#),
        "ssh_cfg:\n{}",
        ssh_cfg
    );
}
