import { useEffect, useState } from "react";
import { api, errText } from "../api";
import {
  Avatar,
  Badge,
  Btn,
  Field,
  Icon,
  Modal,
  SectionTitle,
  copyText,
  initialOf,
  nextLayer,
} from "../components/ui";
import {
  credStoreName,
  credStoreShort,
  normPath,
  pathTail,
  pickFile,
  prettyPath,
} from "../lib/path";
import { AUTH_LABEL, PLATFORM_DEFAULT_HOST, PLATFORM_LABEL, RULE_LABEL } from "../types";
import type {
  AuthKind,
  Credential,
  KeyInfo,
  Platform,
  Profile,
  ProfilePreview,
  Store,
} from "../types";

const COLORS = ["#d94b27", "#0f766e", "#1d4ed8", "#7c3aed", "#b45309", "#15803d", "#3f3f46"];

const blankCred = (auth: AuthKind, host = "github.com"): Credential => ({
  auth,
  host,
  key_path: "",
  alias: "",
  port: null,
  ssh_user: null,
  username: "",
});

const blank = (): Profile => ({
  id: "",
  label: "",
  platform: "github",
  user_name: "",
  user_email: "",
  credentials: [blankCred("https", "github.com")],
  gpg_key_id: null,
  signing: false,
  color: COLORS[0],
  is_default: false,
});

function credBrief(c: Credential, home: string): string {
  if (c.auth === "ssh") {
    const key = c.key_path ? pathTail(prettyPath(c.key_path, home), 1) : "未选私钥";
    const port = c.port ? `:${c.port}` : "";
    return `${c.host || "未填主机"}${port} · ${key}`;
  }
  return `${c.auth}://${c.host || "未填主机"} · ${c.username || "未填用户名"}`;
}

export default function Profiles({
  store,
  keys,
  home,
  platform,
  refresh,
  toast,
  createTick = 0,
}: {
  store: Store;
  keys: KeyInfo[];
  home: string;
  platform: string;
  refresh: () => void;
  toast: (m: string) => void;
  createTick?: number;
}) {
  const [editing, setEditing] = useState<Profile | null>(null);
  const [detail, setDetail] = useState<string | null>(null);
  const [preview, setPreview] = useState<ProfilePreview | null>(null);
  const [previewTab, setPreviewTab] = useState<"git" | "ssh">("git");
  const [shellTab, setShellTab] = useState<"powershell" | "bash">(() =>
    platform === "windows" ? "powershell" : "bash"
  );
  const [confirmDel, setConfirmDel] = useState<Profile | null>(null);
  const [testingIdx, setTestingIdx] = useState<number | null>(null);
  const [kcStatus, setKcStatus] = useState<Record<string, boolean | null>>({});
  const [kcModal, setKcModal] = useState<{ cred: Credential; password: string } | null>(null);
  const [kcBusy, setKcBusy] = useState(false);
  const [drawerZ] = useState(() => nextLayer());
  const storeName = credStoreName(platform);
  const storeShort = credStoreShort(platform);

  useEffect(() => {
    if (createTick > 0) setEditing(blank());
  }, [createTick]);

  const loadProfilePreview = async (id: string) => {
    try {
      const pv = await api.profilePreview(id);
      setPreview(pv);
    } catch {
      setPreview(null);
    }
  };

  const openDetail = (id: string) => {
    setDetail(id);
    setPreviewTab("git");
    setKcStatus({});
    loadProfilePreview(id);
  };

  const save = async (p: Profile) => {
    try {
      await api.saveProfile(p);
      await refresh();
      if (detail && detail === p.id) {
        loadProfilePreview(p.id);
      }
      setEditing(null);
      toast(p.id ? "身份已保存 · 别忘了点「应用变更」写盘" : "已创建身份 · 点「应用变更」写盘生效");
    } catch (e) {
      toast(errText(e));
    }
  };

  const duplicate = async (id: string) => {
    try {
      await api.duplicateProfile(id);
      await refresh();
      toast("已复制身份副本");
    } catch (e) {
      toast(errText(e));
    }
  };

  const del = async (p: Profile) => {
    try {
      await api.deleteProfile(p.id);
      await refresh();
      setConfirmDel(null);
      setDetail(null);
      toast("已删除身份 · 点「应用变更」清理磁盘片段");
    } catch (e) {
      toast(errText(e));
      setConfirmDel(null);
    }
  };

  const testSsh = async (c: Credential, idx: number) => {
    setTestingIdx(idx);
    try {
      const [ok, msg] = await api.testSshKey(c.host, c.key_path, c.port, c.ssh_user);
      toast((ok ? "SSH 验证通过：" : "SSH 连接失败：") + msg);
    } catch (e) {
      toast(errText(e));
    } finally {
      setTestingIdx(null);
    }
  };

  const checkKeychain = async (c: Credential) => {
    const k = `${c.auth}://${c.host}#${c.username}`;
    try {
      const has = await api.checkKeychainPassword(c.auth, c.host, c.username);
      setKcStatus((s) => ({ ...s, [k]: has }));
      toast(
        has
          ? `${storeShort}已保存 ${c.username}@${c.host} 的密码`
          : `${storeShort}里尚未保存该账号的密码`
      );
    } catch (e) {
      toast(`检查${storeShort}失败：` + errText(e));
    }
  };

  const saveKeychain = async () => {
    if (!kcModal) return;
    const { cred, password } = kcModal;
    setKcBusy(true);
    try {
      await api.saveKeychainPassword(cred.auth, cred.host, cred.username, password);
      const k = `${cred.auth}://${cred.host}#${cred.username}`;
      setKcStatus((s) => ({ ...s, [k]: true }));
      setKcModal(null);
      toast(`已安全存入${storeShort}（${cred.username} @ ${cred.host}）`);
    } catch (e) {
      toast("保存失败：" + errText(e));
    } finally {
      setKcBusy(false);
    }
  };

  const clearKeychain = async (c: Credential) => {
    try {
      await api.deleteKeychainPassword(c.auth, c.host, c.username);
      const k = `${c.auth}://${c.host}#${c.username}`;
      setKcStatus((s) => ({ ...s, [k]: false }));
      toast(`已从${storeShort}移除 ${c.username} 的密码`);
    } catch (e) {
      toast("清除失败：" + errText(e));
    }
  };

  const p = detail ? store.profiles.find((x) => x.id === detail) : null;
  const rulesOf = p ? store.rules.filter((r) => r.profile_id === p.id) : [];

  return (
    <>
      <div className="grid-2">
        {store.profiles.map((pr) => (
          <div className="card pcard" key={pr.id} onClick={() => openDetail(pr.id)}>
            <div className="pcard-top">
              <Avatar color={pr.color} initial={initialOf(pr.label)} size="lg" />
              <div className="info">
                <div className="nm">
                  <span>{pr.label}</span>
                  {pr.is_default && <Badge cls="prim">默认</Badge>}
                  <Badge>{PLATFORM_LABEL[pr.platform]}</Badge>
                </div>
                <div className="em">{pr.user_email}</div>
              </div>
            </div>

            <div className="cred-pills">
              {pr.credentials.length === 0 ? (
                <div className="cred-pill">
                  <span className="faint">未配置登录凭据（仅切换署名）</span>
                </div>
              ) : (
                pr.credentials.slice(0, 3).map((c, idx) => (
                  <div className="cred-pill" key={idx}>
                    <Icon name={c.auth === "ssh" ? "key" : "lock"} size={12} />
                    <Badge cls={c.auth === "ssh" ? "ok" : "info"}>
                      {c.auth.toUpperCase()}
                    </Badge>
                    <span className="mono">{credBrief(c, home)}</span>
                  </div>
                ))
              )}
              {pr.credentials.length > 3 && (
                <div className="faint" style={{ fontSize: 11 }}>
                  +{pr.credentials.length - 3} 条更多凭据
                </div>
              )}
            </div>

            <div className="pcard-foot">
              <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                <span>{store.rules.filter((r) => r.profile_id === pr.id).length} 条规则</span>
                {pr.signing && <Badge cls="ok">GPG</Badge>}
              </div>
              <span className="faint">查看详情 →</span>
            </div>
          </div>
        ))}
      </div>

      {store.profiles.length === 0 && (
        <div className="card empty">
          <b>还没有任何身份</b>
          <div>创建一个身份：填写署名信息，并挂载 HTTPS 账号（{storeShort}隔离）或 SSH Key。</div>
          <div style={{ marginTop: 14 }}>
            <Btn kind="primary" onClick={() => setEditing(blank())}>
              新建身份
            </Btn>
          </div>
        </div>
      )}

      {/* 身份详情抽屉 */}
      {p && (
        <>
          <div className="overlay" style={{ zIndex: drawerZ }} onClick={() => setDetail(null)} />
          <aside className="drawer" style={{ zIndex: drawerZ + 1 }}>
            <div className="drawer-head">
              <Avatar color={p.color} initial={initialOf(p.label)} size="lg" />
              <div style={{ flex: 1, minWidth: 0 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                  <span style={{ fontSize: 15, fontWeight: 700 }}>{p.label}</span>
                  {p.is_default && <Badge cls="prim">默认</Badge>}
                </div>
                <div className="mono muted" style={{ fontSize: 11.5 }}>
                  {p.user_name} &lt;{p.user_email}&gt;
                </div>
              </div>
              <Btn kind="ghost" size="sm" onClick={() => setDetail(null)}>
                ✕
              </Btn>
            </div>

            <div className="drawer-body">
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <div className="kv">
                  <span className="k">平台</span>
                  <span className="v">{PLATFORM_LABEL[p.platform]}</span>
                </div>
                <div className="kv">
                  <span className="k">GPG 签名</span>
                  <span className="v">
                    {p.signing ? `已开启${p.gpg_key_id ? ` (${p.gpg_key_id})` : ""}` : "关闭"}
                  </span>
                </div>
              </div>

              <div>
                <SectionTitle>平台凭据（{p.credentials.length}）</SectionTitle>
                {p.credentials.length === 0 && (
                  <div className="muted" style={{ fontSize: 12 }}>
                    未绑定 HTTPS 或 SSH 凭据，点击底部「编辑」添加。
                  </div>
                )}
                <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                  {p.credentials.map((c, idx) => {
                    const kcKey = `${c.auth}://${c.host}#${c.username}`;
                    const hasPw = kcStatus[kcKey];
                    const matchedKey = keys.find(
                      (k) => normPath(k.path, home) === normPath(c.key_path, home)
                    );
                    return (
                      <div className="cred-box" key={idx}>
                        <div className="cred-box-head">
                          <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                            <Badge cls={c.auth === "ssh" ? "ok" : "info"}>
                              {AUTH_LABEL[c.auth]}
                            </Badge>
                            <span className="mono" style={{ fontWeight: 600 }}>
                              {c.host || "—"}
                            </span>
                          </div>
                          {c.auth === "ssh" ? (
                            <div style={{ display: "flex", gap: 4 }}>
                              {matchedKey?.public_key && (
                                <Btn
                                  size="sm"
                                  kind="ghost"
                                  onClick={() => copyText(matchedKey.public_key!, toast, "已复制公钥")}
                                >
                                  复制公钥
                                </Btn>
                              )}
                              <Btn
                                size="sm"
                                disabled={!c.host || !c.key_path || testingIdx === idx}
                                onClick={() => testSsh(c, idx)}
                              >
                                {testingIdx === idx ? <span className="spin" /> : "测试连接"}
                              </Btn>
                            </div>
                          ) : (
                            hasPw !== undefined && (
                              <Badge cls={hasPw ? "ok" : "warn"}>
                                {hasPw ? "已存密码" : "未存密码"}
                              </Badge>
                            )
                          )}
                        </div>

                        {c.auth === "ssh" ? (
                          <div className="mono muted" style={{ fontSize: 11 }}>
                            私钥：{c.key_path ? prettyPath(c.key_path, home) : "未选择"}
                            {c.port ? ` · 端口 ${c.port}` : ""}
                            {c.ssh_user ? ` · 用户 ${c.ssh_user}` : ""}
                          </div>
                        ) : (
                          <>
                            <div className="mono muted" style={{ fontSize: 11.5 }}>
                              登录用户名：<b style={{ color: "var(--fg)" }}>{c.username || "—"}</b>
                            </div>
                            <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 2 }}>
                              <Btn
                                size="sm"
                                disabled={!c.host || !c.username}
                                onClick={() => setKcModal({ cred: c, password: "" })}
                              >
                                <Icon name="lock" size={12} /> 存入/更新密码
                              </Btn>
                              <Btn
                                size="sm"
                                kind="ghost"
                                disabled={!c.host || !c.username}
                                onClick={() => checkKeychain(c)}
                              >
                                检查凭据状态
                              </Btn>
                              <Btn
                                size="sm"
                                kind="danger"
                                disabled={!c.host || !c.username}
                                onClick={() => clearKeychain(c)}
                              >
                                清除密码
                              </Btn>
                            </div>
                          </>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>

              <div>
                <SectionTitle>关联规则（{rulesOf.length}）</SectionTitle>
                {rulesOf.map((r) => (
                  <div
                    key={r.id}
                    style={{
                      display: "flex",
                      gap: 6,
                      alignItems: "center",
                      fontSize: 12,
                      marginBottom: 5,
                    }}
                  >
                    <Badge>{RULE_LABEL[r.kind]}</Badge>
                    <span className="mono muted">{r.pattern}</span>
                    {!r.enabled && <Badge cls="warn">停用</Badge>}
                  </div>
                ))}
                {rulesOf.length === 0 && (
                  <div className="muted" style={{ fontSize: 12 }}>
                    还没有规则指向这个身份
                  </div>
                )}
              </div>

              <div>
                <SectionTitle
                  right={
                    <div style={{ display: "flex", gap: 4, alignItems: "center" }}>
                      {preview?.ssh_config && (
                        <div className="seg">
                          <button
                            className={previewTab === "git" ? "active" : ""}
                            onClick={() => setPreviewTab("git")}
                          >
                            gitconfig
                          </button>
                          <button
                            className={previewTab === "ssh" ? "active" : ""}
                            onClick={() => setPreviewTab("ssh")}
                          >
                            sshconfig
                          </button>
                        </div>
                      )}
                      <Btn
                        size="sm"
                        kind="ghost"
                        onClick={() =>
                          copyText(
                            previewTab === "ssh"
                              ? (preview?.ssh_config ?? "")
                              : (preview?.gitconfig ?? ""),
                            toast
                          )
                        }
                      >
                        <Icon name="copy" size={12} /> 复制
                      </Btn>
                    </div>
                  }
                >
                  生成的配置片段
                </SectionTitle>
                <div className="code">
                  {previewTab === "ssh"
                    ? (preview?.ssh_config ?? "（无 SSH 凭据）")
                    : (preview?.gitconfig ?? "加载中…")}
                </div>
              </div>

              <div>
                {(() => {
                  const psCmd = `$env:GIT_AUTHOR_NAME="${p.user_name}"\n$env:GIT_AUTHOR_EMAIL="${p.user_email}"\n$env:GIT_COMMITTER_NAME=$env:GIT_AUTHOR_NAME\n$env:GIT_COMMITTER_EMAIL=$env:GIT_AUTHOR_EMAIL`;
                  const shCmd = `export GIT_AUTHOR_NAME="${p.user_name}"\nexport GIT_AUTHOR_EMAIL="${p.user_email}"\nexport GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME"\nexport GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"`;
                  const activeCmd = shellTab === "powershell" ? psCmd : shCmd;
                  return (
                    <>
                      <SectionTitle
                        right={
                          <div style={{ display: "flex", gap: 4, alignItems: "center" }}>
                            <div className="seg">
                              <button
                                className={shellTab === "powershell" ? "active" : ""}
                                onClick={() => setShellTab("powershell")}
                              >
                                PowerShell
                              </button>
                              <button
                                className={shellTab === "bash" ? "active" : ""}
                                onClick={() => setShellTab("bash")}
                              >
                                Bash
                              </button>
                            </div>
                            <Btn
                              size="sm"
                              kind="ghost"
                              onClick={() => copyText(activeCmd, toast, "已复制临时切换命令")}
                            >
                              <Icon name="copy" size={12} /> 复制
                            </Btn>
                          </div>
                        }
                      >
                        临时切换（仅当前终端会话）
                      </SectionTitle>
                      <div className="code">{activeCmd}</div>
                    </>
                  );
                })()}
              </div>
            </div>

            <div className="drawer-foot">
              <Btn size="sm" kind="ghost" onClick={() => duplicate(p.id)}>
                复制身份
              </Btn>
              <Btn size="sm" kind="danger" onClick={() => setConfirmDel(p)}>
                删除
              </Btn>
              <div style={{ flex: 1 }} />
              <Btn onClick={() => setEditing({ ...p, credentials: p.credentials.map((c) => ({ ...c })) })}>
                编辑
              </Btn>
              {!p.is_default && (
                <Btn
                  kind="primary"
                  onClick={async () => {
                    try {
                      await api.setDefault(p.id);
                      await refresh();
                      toast("已设为默认身份 · 别忘了点「应用变更」");
                    } catch (e) {
                      toast(errText(e));
                    }
                  }}
                >
                  设为默认
                </Btn>
              )}
            </div>
          </aside>
        </>
      )}

      {editing && (
        <ProfileForm
          initial={editing}
          store={store}
          keys={keys}
          home={home}
          platform={platform}
          toast={toast}
          onKeysChanged={refresh}
          onClose={() => setEditing(null)}
          onSave={save}
        />
      )}

      {kcModal && (
        <Modal
          title={`存入${storeShort}（不存明文文件）`}
          width={460}
          onClose={() => setKcModal(null)}
          footer={
            <>
              <Btn onClick={() => setKcModal(null)}>取消</Btn>
              <Btn
                kind="primary"
                disabled={!kcModal.password || kcBusy}
                onClick={saveKeychain}
              >
                {kcBusy ? <span className="spin" /> : "安全存入"}
              </Btn>
            </>
          }
        >
          <div className="form">
            <div className="verdict ok">
              <div>
                将写入{storeName}三元组：
                <span className="mono" style={{ display: "block", marginTop: 4 }}>
                  {kcModal.cred.auth}://{kcModal.cred.host} · 账号 {kcModal.cred.username}
                </span>
              </div>
            </div>
            <Field
              label="密码 / Personal Access Token (PAT)"
              hint="GitHub / GitLab 建议填 Personal Access Token；公司内网仓库填登录密码"
            >
              <input
                type="password"
                className="inp mono"
                autoFocus
                value={kcModal.password}
                placeholder="输入密码或 Token"
                onChange={(e) => setKcModal({ ...kcModal, password: e.target.value })}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && kcModal.password) saveKeychain();
                }}
              />
            </Field>
          </div>
        </Modal>
      )}

      {confirmDel && (
        <Modal
          title="删除身份？"
          onClose={() => setConfirmDel(null)}
          footer={
            <>
              <Btn onClick={() => setConfirmDel(null)}>取消</Btn>
              <Btn kind="danger" onClick={() => del(confirmDel)}>
                确认删除
              </Btn>
            </>
          }
        >
          <div style={{ fontSize: 13, lineHeight: 1.7 }}>
            即将删除 <b>{confirmDel.label}</b>（<span className="mono">{confirmDel.user_email}</span>）。
            若仍有规则引用它会被自动阻断，需要先修改那些规则。
          </div>
        </Modal>
      )}
    </>
  );
}

function ProfileForm({
  initial,
  store,
  keys,
  home,
  platform,
  toast,
  onKeysChanged,
  onClose,
  onSave,
}: {
  initial: Profile;
  store: Store;
  keys: KeyInfo[];
  home: string;
  platform: string;
  toast: (m: string) => void;
  onKeysChanged: () => void;
  onClose: () => void;
  onSave: (p: Profile) => void;
}) {
  const storeName = credStoreName(platform);
  const storeShort = credStoreShort(platform);
  const [p, setP] = useState<Profile>(initial);
  const [genTargetIdx, setGenTargetIdx] = useState<number | null>(null);
  const [genName, setGenName] = useState("id_ed25519_custom");
  const [genBusy, setGenBusy] = useState(false);

  const set = <K extends keyof Profile>(k: K, v: Profile[K]) => setP((x) => ({ ...x, [k]: v }));
  const setCred = (i: number, patch: Partial<Credential>) =>
    setP((x) => ({
      ...x,
      credentials: x.credentials.map((c, j) => (j === i ? { ...c, ...patch } : c)),
    }));

  const dupEmail =
    p.user_email.trim().length > 0 &&
    store.profiles.some(
      (x) => x.id !== p.id && x.user_email.toLowerCase() === p.user_email.trim().toLowerCase()
    );

  const valid = p.label.trim() && p.user_name.trim() && p.user_email.includes("@");

  const changePlatform = (next: Platform) => {
    const prevDef = PLATFORM_DEFAULT_HOST[p.platform];
    const nextDef = PLATFORM_DEFAULT_HOST[next];
    setP((x) => ({
      ...x,
      platform: next,
      credentials: x.credentials.map((c, idx) =>
        idx === 0 && (!c.host || c.host === prevDef) && nextDef ? { ...c, host: nextDef } : c
      ),
    }));
  };

  const doGenerateKey = async () => {
    if (genTargetIdx === null) return;
    setGenBusy(true);
    try {
      const info = await api.generateSshKey(genName, p.user_email || p.label || "git");
      setCred(genTargetIdx, { key_path: info.path });
      setGenTargetIdx(null);
      onKeysChanged();
      if (info.public_key) {
        await copyText(info.public_key, toast, `已生成 ${info.name} 并复制公钥`);
      } else {
        toast(`已生成私钥 ${info.name}`);
      }
    } catch (e) {
      toast(errText(e));
    } finally {
      setGenBusy(false);
    }
  };

  return (
    <>
      <Modal
        title={initial.id ? "编辑身份" : "新建身份"}
        width={680}
        onClose={onClose}
        footer={
          <>
            <Btn onClick={onClose}>取消</Btn>
            <Btn kind="primary" disabled={!valid} onClick={() => onSave(p)}>
              保存身份
            </Btn>
          </>
        }
      >
        <div className="form">
          <div className="form-row">
            <Field label="显示名">
              <input
                className="inp"
                value={p.label}
                placeholder="例如：公司 Bitbucket / 个人 GitHub"
                onChange={(e) => set("label", e.target.value)}
              />
            </Field>
            <Field label="常用平台">
              <select
                className="inp"
                value={p.platform}
                onChange={(e) => changePlatform(e.target.value as Platform)}
              >
                {Object.entries(PLATFORM_LABEL).map(([k, v]) => (
                  <option key={k} value={k}>
                    {v}
                  </option>
                ))}
              </select>
            </Field>
          </div>

          <div className="form-row">
            <Field label="user.name（提交署名）">
              <input
                className="inp"
                value={p.user_name}
                placeholder="Lun Wang"
                onChange={(e) => set("user_name", e.target.value)}
              />
            </Field>
            <Field
              label="user.email（提交邮箱）"
              hint={
                dupEmail
                  ? "⚠️ 已有其他身份使用相同邮箱：如果只是平台不同，更推荐在一个身份里挂多条凭据"
                  : "Git 靠邮箱识别作者，同一邮箱可在下方同时挂 GitHub / Gitee / GitLab 多条凭据"
              }
            >
              <input
                className="inp mono"
                value={p.user_email}
                placeholder="lun@personal.dev"
                onChange={(e) => set("user_email", e.target.value)}
              />
            </Field>
          </div>

          <Field label="标识色">
            <div style={{ display: "flex", gap: 8 }}>
              {COLORS.map((c) => (
                <button
                  key={c}
                  onClick={() => set("color", c)}
                  style={{
                    width: 22,
                    height: 22,
                    borderRadius: 7,
                    background: c,
                    outline: p.color === c ? "2px solid var(--fg)" : "none",
                    outlineOffset: 2,
                  }}
                />
              ))}
            </div>
          </Field>

          <div>
            <div
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "center",
                marginBottom: 8,
                gap: 8,
                flexWrap: "wrap",
              }}
            >
              <label style={{ fontSize: 11.5, fontWeight: 620, color: "var(--muted)" }}>
                登录凭据（可挂多条，HTTPS 账号密码与 SSH Key 可混用）
              </label>
              <div style={{ display: "flex", gap: 6 }}>
                <Btn
                  size="sm"
                  onClick={() =>
                    setP((x) => ({
                      ...x,
                      credentials: [
                        ...x.credentials,
                        blankCred("https", PLATFORM_DEFAULT_HOST[x.platform] || ""),
                      ],
                    }))
                  }
                >
                  + HTTPS/HTTP 账号
                </Btn>
                <Btn
                  size="sm"
                  onClick={() =>
                    setP((x) => ({
                      ...x,
                      credentials: [
                        ...x.credentials,
                        blankCred("ssh", PLATFORM_DEFAULT_HOST[x.platform] || "github.com"),
                      ],
                    }))
                  }
                >
                  + SSH Key
                </Btn>
              </div>
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              {p.credentials.map((c, i) => (
                <div className="cred-box" key={i}>
                  <div className="cred-box-head">
                    <div className="seg">
                      {(["https", "http", "ssh"] as AuthKind[]).map((kind) => (
                        <button
                          key={kind}
                          className={c.auth === kind ? "active" : ""}
                          onClick={() => setCred(i, { auth: kind })}
                        >
                          {kind.toUpperCase()}
                        </button>
                      ))}
                    </div>
                    <Btn
                      size="sm"
                      kind="ghost"
                      onClick={() =>
                        setP((x) => ({
                          ...x,
                          credentials: x.credentials.filter((_, j) => j !== i),
                        }))
                      }
                    >
                      移除
                    </Btn>
                  </div>

                  {c.auth === "ssh" ? (
                    <>
                      <div style={{ display: "grid", gridTemplateColumns: "1fr 1.6fr", gap: 8 }}>
                        <Field label="主机（如 github.com）">
                          <input
                            className="inp mono"
                            value={c.host}
                            placeholder="github.com"
                            onChange={(e) => setCred(i, { host: e.target.value })}
                          />
                        </Field>
                        <Field label="私钥文件">
                          <div style={{ display: "flex", gap: 5 }}>
                            <select
                              className="inp"
                              style={{ flex: 1, minWidth: 0 }}
                              value={
                                keys.find((k) => normPath(k.path, home) === normPath(c.key_path, home))
                                  ?.path ?? c.key_path
                              }
                              onChange={(e) => setCred(i, { key_path: e.target.value })}
                            >
                              <option value="">选择 ~/.ssh 私钥…</option>
                              {keys.map((k) => (
                                <option key={k.path} value={k.path}>
                                  {k.name} {k.in_agent ? "·已入 agent" : ""}
                                </option>
                              ))}
                              {c.key_path &&
                                !keys.some(
                                  (k) => normPath(k.path, home) === normPath(c.key_path, home)
                                ) && (
                                  <option value={c.key_path}>{prettyPath(c.key_path, home)}</option>
                                )}
                            </select>
                            <Btn
                              size="sm"
                              className="field-btn"
                              onClick={async () => {
                                const f = await pickFile("选择 SSH 私钥文件");
                                if (f) setCred(i, { key_path: f });
                              }}
                            >
                              浏览
                            </Btn>
                            <Btn
                              size="sm"
                              className="field-btn"
                              onClick={() => {
                                const slug = (c.host || "git").split(".")[0].replace(/[^a-z0-9]/gi, "");
                                setGenName(`id_ed25519_${slug || "key"}`);
                                setGenTargetIdx(i);
                              }}
                            >
                              生成
                            </Btn>
                          </div>
                        </Field>
                      </div>
                      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>
                        <Field label="SSH 端口（可选，默认 22）">
                          <input
                            className="inp mono"
                            value={c.port ?? ""}
                            placeholder="22 或 7999"
                            onChange={(e) => {
                              const n = parseInt(e.target.value, 10);
                              setCred(i, { port: Number.isFinite(n) && n > 0 ? n : null });
                            }}
                          />
                        </Field>
                        <Field label="SSH 用户（可选，默认 git）">
                          <input
                            className="inp mono"
                            value={c.ssh_user ?? ""}
                            placeholder="git"
                            onChange={(e) => setCred(i, { ssh_user: e.target.value || null })}
                          />
                        </Field>
                      </div>
                    </>
                  ) : (
                    <>
                      <div style={{ display: "grid", gridTemplateColumns: "1.2fr 1fr", gap: 8 }}>
                        <Field label="主机（可含端口，不含 https://）">
                          <input
                            className="inp mono"
                            value={c.host}
                            placeholder="github.com 或 git.company.com:7990"
                            onChange={(e) => setCred(i, { host: e.target.value })}
                          />
                        </Field>
                        <Field label="登录用户名">
                          <input
                            className="inp mono"
                            value={c.username}
                            placeholder={`用于区分${storeShort}密码`}
                            onChange={(e) => setCred(i, { username: e.target.value })}
                          />
                        </Field>
                      </div>
                      <div className="hint">
                        保存后可在身份详情抽屉里把密码/Token 存入 {storeName}（按{" "}
                        <span className="mono">
                          {c.auth}://{c.host || "host"} + {c.username || "用户名"}
                        </span>{" "}
                        隔离）。
                      </div>
                    </>
                  )}
                </div>
              ))}
            </div>
          </div>

          <div style={{ display: "flex", gap: 12, alignItems: "center", paddingTop: 4 }}>
            <label style={{ display: "flex", gap: 7, alignItems: "center", fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={p.signing}
                onChange={(e) => set("signing", e.target.checked)}
              />
              启用 GPG 提交签名
            </label>
            {p.signing && (
              <input
                className="inp mono"
                style={{ width: 220 }}
                value={p.gpg_key_id ?? ""}
                placeholder="GPG Key ID"
                onChange={(e) => set("gpg_key_id", e.target.value || null)}
              />
            )}
          </div>
        </div>
      </Modal>

      {genTargetIdx !== null && (
        <Modal
          title="生成新的 ED25519 SSH 密钥"
          width={440}
          onClose={() => setGenTargetIdx(null)}
          footer={
            <>
              <Btn onClick={() => setGenTargetIdx(null)}>取消</Btn>
              <Btn kind="primary" disabled={!genName.trim() || genBusy} onClick={doGenerateKey}>
                {genBusy ? <span className="spin" /> : "生成并复制公钥"}
              </Btn>
            </>
          }
        >
          <div className="form">
            <Field label="私钥文件名（保存在 ~/.ssh/ 下）">
              <input
                className="inp mono"
                value={genName}
                onChange={(e) => setGenName(e.target.value)}
                placeholder="id_ed25519_github"
              />
            </Field>
            <div className="hint">
              将执行 <span className="mono">ssh-keygen -t ed25519</span> 生成密钥并
              {platform === "windows" ? "自动收紧 NTFS 访问权限" : "将权限设为 600"}
              ，生成后自动复制公钥供粘贴到 GitHub / GitLab / Gitee。
            </div>
          </div>
        </Modal>
      )}
    </>
  );
}
