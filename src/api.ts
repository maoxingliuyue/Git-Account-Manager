import { invoke } from "@tauri-apps/api/core";
import type {
  ApplyPlan,
  FixResult,
  KeyInfo,
  Profile,
  ProfilePreview,
  RepoEntry,
  Resolution,
  Rule,
  Settings,
  Snapshot,
  Store,
  Tag,
} from "./types";

export const api = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  setWindowTheme: (mode: "system" | "light" | "dark") =>
    invoke<void>("set_window_theme", { mode }),

  saveProfile: (profile: Profile) => invoke<Store>("save_profile", { profile }),
  duplicateProfile: (id: string) => invoke<Store>("duplicate_profile", { id }),
  deleteProfile: (id: string) => invoke<Store>("delete_profile", { id }),
  setDefault: (id: string) => invoke<Store>("set_default", { id }),
  profilePreview: (id: string) => invoke<ProfilePreview>("profile_preview", { id }),

  saveRule: (rule: Rule) => invoke<Store>("save_rule", { rule }),
  deleteRule: (id: string) => invoke<Store>("delete_rule", { id }),
  reorderRules: (ids: string[]) => invoke<Store>("reorder_rules", { ids }),
  toggleRule: (id: string, enabled: boolean) => invoke<Store>("toggle_rule", { id, enabled }),

  updateSettings: (settings: Settings) => invoke<Store>("update_settings", { settings }),

  saveTag: (tag: Tag) => invoke<Store>("save_tag", { tag }),
  deleteTag: (id: string) => invoke<Store>("delete_tag", { id }),
  setRepoTag: (path: string, tagId: string | null) =>
    invoke<Store>("set_repo_tag", { path, tagId }),

  ignoreRepo: (path: string) => invoke<Store>("ignore_repo", { path }),
  unignoreRepo: (path: string) => invoke<Store>("unignore_repo", { path }),

  resolve: (input: string) => invoke<Resolution>("resolve", { input }),
  scanRepos: () => invoke<RepoEntry[]>("scan_repos"),
  repoDetail: (path: string) => invoke<RepoEntry>("repo_detail", { path }),
  fixRepo: (
    path: string,
    profileId: string,
    opts?: { clearLocal?: boolean; applyNow?: boolean }
  ) =>
    invoke<FixResult>("fix_repo", {
      path,
      profileId,
      clearLocal: opts?.clearLocal ?? true,
      applyNow: opts?.applyNow ?? true,
    }),
  batchFixRepos: (
    items: { path: string; profile_id: string }[],
    opts?: { clearLocal?: boolean; applyNow?: boolean }
  ) =>
    invoke<FixResult>("batch_fix_repos", {
      items,
      clearLocal: opts?.clearLocal ?? true,
      applyNow: opts?.applyNow ?? true,
    }),
  clearLocalIdentity: (path: string) => invoke<number>("clear_local_identity", { path }),

  preview: () => invoke<ApplyPlan>("preview"),
  applyConfig: () => invoke<ApplyPlan>("apply_config"),
  rollback: (backup: string) => invoke<number>("rollback", { backup }),
  listBackups: () => invoke<string[]>("list_backups"),

  listKeys: () => invoke<KeyInfo[]>("list_keys"),
  testSshKey: (
    host: string,
    keyPath: string,
    port?: number | null,
    sshUser?: string | null
  ) =>
    invoke<[boolean, string]>("test_ssh_key", {
      host,
      keyPath,
      port: port ?? null,
      sshUser: sshUser ?? null,
    }),
  generateSshKey: (filename: string, comment: string) =>
    invoke<KeyInfo>("generate_ssh_key", { filename, comment }),
  fixKeyPermission: (path: string) => invoke<void>("fix_key_permission", { path }),

  checkKeychainPassword: (protocol: string, host: string, username: string) =>
    invoke<boolean>("check_keychain_password", { protocol, host, username }),
  saveKeychainPassword: (
    protocol: string,
    host: string,
    username: string,
    password: string
  ) => invoke<void>("save_keychain_password", { protocol, host, username, password }),
  deleteKeychainPassword: (protocol: string, host: string, username: string) =>
    invoke<void>("delete_keychain_password", { protocol, host, username }),

  storeJson: () => invoke<string>("store_json"),
  importJson: (json: string) => invoke<Store>("import_json", { json }),
};

export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}
