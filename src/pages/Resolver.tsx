import { useState } from "react";
import { api, errText } from "../api";
import { Avatar, Badge, Btn, Empty, SectionTitle, initialOf } from "../components/ui";
import { credStoreShort, pickFolder, prettyPath } from "../lib/path";
import type { Resolution, Store } from "../types";

export default function Resolver({
  store,
  home,
  platform,
  toast,
  onRefresh,
}: {
  store: Store;
  home: string;
  platform: string;
  toast: (m: string) => void;
  onRefresh: () => void;
}) {
  const storeShort = credStoreShort(platform);
  const [input, setInput] = useState("");
  const [res, setRes] = useState<Resolution | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");

  const run = async (v?: string) => {
    const q = (v ?? input).trim();
    if (!q) return;
    setBusy(true);
    setErr("");
    try {
      setRes(await api.resolve(q));
    } catch (e) {
      setErr(errText(e));
    } finally {
      setBusy(false);
    }
  };

  const pick = async () => {
    try {
      const dir = await pickFolder("选择要预演的仓库或目录");
      if (!dir) return;
      const shown = prettyPath(dir, home);
      setInput(shown);
      run(shown);
    } catch (e) {
      setErr(errText(e));
    }
  };

  const clearLocal = async () => {
    if (!res) return;
    try {
      await api.clearLocalIdentity(res.normalized.replace(/[\\/]+$/, ""));
      toast("已清除该仓库本地 .git/config 覆盖");
      onRefresh();
      run(res.input);
    } catch (e) {
      toast(errText(e));
    }
  };

  const p = res ? store.profiles.find((x) => x.id === res.profile_id) : null;

  return (
    <>
      <div className="card">
        <div style={{ display: "flex", gap: 8, padding: 14 }}>
          <div className="rfield">
            <span className="faint">›</span>
            <input
              value={input}
              placeholder="选择本地仓库文件夹，或粘贴任意路径 / remote URL（如 https://github.com/org/repo.git）"
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") run();
              }}
              autoFocus
            />
          </div>
          <Btn onClick={pick}>选择目录…</Btn>
          <Btn kind="primary" onClick={() => run()} disabled={busy}>
            {busy ? <span className="spin" /> : "解析"}
          </Btn>
        </div>
      </div>

      {err && (
        <div
          className="card"
          style={{ padding: 14, marginTop: 12, color: "var(--bad)", fontSize: 12.5 }}
        >
          {err}
        </div>
      )}

      {!res && !err && (
        <div style={{ marginTop: 16 }}>
          <Empty
            title="选择仓库目录，或者粘贴 remote URL 开始预演"
            hint="如果选的是本机已有仓库，会自动读取它的 remote 与本地 .git/config 覆盖，结果与真实 git 严格一致。"
          />
        </div>
      )}

      {res && (
        <>
          {res.remote && res.input_kind === "path" && (
            <div className="muted" style={{ fontSize: 12, marginTop: 12 }}>
              已自动读取该仓库的 remote：<span className="mono">{res.remote}</span>
            </div>
          )}

          {res.local_override_email && (
            <div className="verdict bad" style={{ marginTop: 12 }}>
              <div style={{ flex: 1 }}>
                <b>发现仓库本地 .git/config 覆盖！</b>
                该仓库里硬写了 <span className="mono">user.email = {res.local_override_email}</span>
                （本地配置优先级高于下方所有全局规则）。
                <div style={{ marginTop: 8 }}>
                  <Btn size="sm" kind="primary" onClick={clearLocal}>
                    一键清除本地覆盖
                  </Btn>
                </div>
              </div>
            </div>
          )}

          {res.protocol_mismatch && (
            <div className="verdict warn" style={{ marginTop: 12 }}>
              <div>
                <b>凭据协议提醒：</b>
                {res.protocol_mismatch}
              </div>
            </div>
          )}

          <SectionTitle>规则评估（从上到下，首个命中生效）</SectionTitle>
          <div className="card">
            {res.matches.length === 0 && (
              <div className="empty" style={{ padding: 24 }}>
                还没有任何规则，将走默认身份
              </div>
            )}
            {res.matches.map((m) => (
              <div className={`eval ${m.hit ? "hit" : "skip"}`} key={m.rule_id}>
                <span className="mark">{m.hit ? "✓" : "·"}</span>
                <div>
                  <div style={{ fontWeight: m.hit ? 640 : 420 }}>
                    <Badge>{m.kind_label}</Badge>{" "}
                    <span className="mono" style={{ fontSize: 11.5 }}>
                      {m.pattern}
                    </span>
                  </div>
                  <div className="why">{m.reason}</div>
                </div>
                <span className="muted" style={{ fontSize: 12 }}>
                  {m.profile_label}
                </span>
              </div>
            ))}
          </div>

          <SectionTitle>最终生效配置</SectionTitle>
          <div className="card">
            <div className="result">
              <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                <Avatar color={p?.color ?? "#888"} initial={initialOf(res.profile_label)} size="lg" />
                <div>
                  <div style={{ fontSize: 15, fontWeight: 700, display: "flex", gap: 6, alignItems: "center" }}>
                    {res.profile_label}
                    {res.is_default && <Badge cls="warn">兜底默认</Badge>}
                    {res.auth_kind && (
                      <Badge cls={res.auth_kind === "ssh" ? "ok" : "info"}>
                        {res.auth_kind.toUpperCase()}
                      </Badge>
                    )}
                  </div>
                  <div className="mono muted" style={{ fontSize: 12 }}>
                    {res.user_name} &lt;{res.user_email}&gt;
                  </div>
                </div>
              </div>

              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <div className="kv">
                  <span className="k">user.name</span>
                  <span className="v">{res.user_name || "—"}</span>
                </div>
                <div className="kv">
                  <span className="k">user.email</span>
                  <span className="v">{res.user_email || "—"}</span>
                </div>
                <div className="kv">
                  <span className="k">GPG 签名</span>
                  <span className="v">{res.effective_signing ? "开启 (gpgsign = true)" : "关闭"}</span>
                </div>
                {res.http_username && (
                  <>
                    <div className="kv">
                      <span className="k">HTTPS 账号</span>
                      <span className="v">{res.http_username}</span>
                    </div>
                    <div className="kv">
                      <span className="k">凭据作用域</span>
                      <span className="v">{res.http_credential_url}（{storeShort}隔离）</span>
                    </div>
                  </>
                )}
                {res.ssh_key && (
                  <>
                    <div className="kv">
                      <span className="k">SSH 私钥</span>
                      <span className="v">{prettyPath(res.ssh_key, home)}</span>
                    </div>
                    <div className="kv">
                      <span className="k">sshCommand</span>
                      <span className="v">{res.ssh_command ?? "—"}</span>
                    </div>
                  </>
                )}
              </div>

              <div>
                <div style={{ fontSize: 12, color: "var(--muted)", marginBottom: 6 }}>来源链</div>
                <div className="chain">{res.source_chain.join("\n")}</div>
              </div>

              <div className={`verdict ${res.is_default ? "warn" : "ok"}`}>
                <div>
                  {res.is_default ? (
                    <>
                      <b>走的是默认身份。</b>
                      如果这里应该用别的身份，去「绑定规则」加一条目录或 URL 规则即可。
                    </>
                  ) : (
                    <>
                      <b>在这里提交将使用「{res.profile_label}」。</b>
                      {res.http_username && (
                        <>
                          {" "}
                          推拉时自动携带用户名 <span className="mono">{res.http_username}</span>{" "}
                          从{storeShort}取对应密码/Token。
                        </>
                      )}
                      {res.ssh_key && (
                        <>
                          {" "}
                          SSH 连接通过 <span className="mono">core.sshCommand</span> 强制使用专属私钥。
                        </>
                      )}
                    </>
                  )}
                </div>
              </div>
            </div>
          </div>
        </>
      )}
    </>
  );
}
