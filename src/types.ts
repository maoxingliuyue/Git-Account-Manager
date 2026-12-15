export type Platform = "github" | "gitlab" | "gitee" | "bitbucket" | "generic";
export type AuthKind = "ssh" | "https" | "http";
export type RuleKind = "dir" | "url" | "repo_pin";
export type RepoStatus = "ok" | "mismatch" | "unbound" | "unclaimed" | "no_remote";

export interface Credential {
  auth: AuthKind;
  host: string;
  key_path: string;
  alias: string;
  port: number | null;
  ssh_user: string | null;
  username: string;
}

export interface Profile {
  id: string;
  label: string;
  platform: Platform;
  user_name: string;
  user_email: string;
  credentials: Credential[];
  gpg_key_id: string | null;
  signing: boolean;
  color: string;
  is_default: boolean;
}

export interface ProfilePreview {
  gitconfig: string;
  ssh_config: string | null;
}

export interface Rule {
  id: string;
  profile_id: string;
  kind: RuleKind;
  pattern: string;
  enabled: boolean;
}

export interface Settings {
  scan_roots: string[];
  guard_enabled: boolean;
  guard_mode: "block" | "warn";
}

export interface Tag {
  id: string;
  label: string;
  color: string;
}

export interface Store {
  version: number;
  profiles: Profile[];
  rules: Rule[];
  tags: Tag[];
  repo_tags: Record<string, string>;
  ignored_repos: string[];
  settings: Settings;
}

export interface Snapshot {
  store: Store;
  platform: string;
  home: string;
  data_dir: string;
  git_version: string;
  hasconfig: boolean;
  credential_helper: string | null;
  gitconfig_path: string;
  ssh_gam_dir: string;
  pending_count: number;
  conflicts: string[];
}

export interface MatchInfo {
  rule_id: string;
  kind: RuleKind;
  kind_label: string;
  pattern: string;
  profile_label: string;
  hit: boolean;
  reason: string;
}

export interface Resolution {
  input: string;
  input_kind: "path" | "url";
  normalized: string;
  remote: string | null;
  matches: MatchInfo[];
  winner_rule_id: string | null;
  profile_id: string;
  profile_label: string;
  user_name: string;
  user_email: string;
  is_default: boolean;
  auth_kind: AuthKind | null;
  ssh_alias: string | null;
  ssh_key: string | null;
  ssh_command: string | null;
  http_username: string | null;
  http_credential_url: string | null;
  effective_signing: boolean;
  local_override_email: string | null;
  local_override_name: string | null;
  protocol_mismatch: string | null;
  source_chain: string[];
  git_version_ok: boolean;
}

export interface RepoEntry {
  path: string;
  remote: string | null;
  remote_protocol: string | null;
  current_name: string | null;
  current_email: string | null;
  current_source: string | null;
  current_scope: string | null;
  has_local_override: boolean;
  expected_profile_id: string;
  expected_label: string;
  expected_name: string;
  expected_email: string;
  expected_auth_summary: string | null;
  winner_rule_id: string | null;
  auth_warning: string | null;
  status: RepoStatus;
  tag_id: string | null;
  fixed: boolean;
}

export interface FixResult {
  store: Store;
  cleared_local: number;
  applied_files: number;
}

export interface FileChange {
  path: string;
  label: string;
  before: string;
  after: string;
  existed: boolean;
  removed: boolean;
}

export interface ApplyPlan {
  changes: FileChange[];
  backup_dir: string | null;
  conflicts: string[];
}

export interface KeyInfo {
  name: string;
  path: string;
  fingerprint: string;
  kind: string;
  perms_ok: boolean;
  in_agent: boolean;
  public_key: string | null;
}

export const PLATFORM_LABEL: Record<Platform, string> = {
  github: "GitHub",
  gitlab: "GitLab",
  gitee: "Gitee",
  bitbucket: "Bitbucket",
  generic: "其他",
};

export const PLATFORM_DEFAULT_HOST: Record<Platform, string> = {
  github: "github.com",
  gitlab: "gitlab.com",
  gitee: "gitee.com",
  bitbucket: "bitbucket.org",
  generic: "",
};

export const AUTH_LABEL: Record<AuthKind, string> = {
  https: "HTTPS 账号密码",
  http: "HTTP 账号密码",
  ssh: "SSH Key",
};

export const RULE_LABEL: Record<RuleKind, string> = {
  dir: "目录",
  url: "远程 URL",
  repo_pin: "单仓库",
};

export const STATUS_META: Record<RepoStatus, { cls: string; text: string }> = {
  ok: { cls: "ok", text: "一致" },
  mismatch: { cls: "bad", text: "不匹配" },
  unbound: { cls: "warn", text: "未绑定" },
  unclaimed: { cls: "unk", text: "未认领" },
  no_remote: { cls: "none", text: "无远程" },
};
