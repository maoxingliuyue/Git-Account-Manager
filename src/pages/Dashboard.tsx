import { api, errText } from "../api";
import { Avatar, Badge, Btn, SectionTitle, initialOf } from "../components/ui";
import { credStoreShort, pathTail } from "../lib/path";
import type { KeyInfo, RepoEntry, RepoStatus, Snapshot, Store } from "../types";
import type { PageKey } from "../App";

export default function Dashboard({
  store,
  repos,
  keys,
  snap,
  scanning,
  onScan,
  onOpenApply,
  toast,
  go,
  refresh,
}: {
  store: Store;
  repos: RepoEntry[] | null;
  keys: KeyInfo[];
  snap: Snapshot;
  scanning: boolean;
  onScan: () => void;
  onOpenApply: () => void;
  toast: (m: string) => void;
  go: (p: PageKey, preset?: "all" | RepoStatus) => void;
  refresh: () => void;
}) {
  const def = store.profiles.find((p) => p.is_default) ?? store.profiles[0];
  const all = repos ?? [];
  const okCount = all.filter((r) => r.status === "ok").length;
  const bad = all.filter((r) => r.status === "mismatch");
  const unbound = all.filter((r) => r.status === "unbound");
  const unclaimed = all.filter((r) => r.status === "unclaimed");
  const authWarns = all.filter((r) => !!r.auth_warning);
  const badKeys = keys.filter((k) => !k.perms_ok);

  // 准确计算待处理事项数（不再写死成 2）
  const healthCount =
    (snap.pending_count > 0 ? 1 : 0) +
    (bad.length > 0 ? 1 : 0) +
    (authWarns.length > 0 ? 1 : 0) +
    badKeys.length +
    snap.conflicts.length +
    (!snap.hasconfig ? 1 : 0);

  // 按期望身份统计（与仓库页标签页口径严格一致），使用 profile.id 作 key
  const dist = store.profiles
    .map((p) => ({
      id: p.id,
      label: p.label,
      color: p.color,
      n: all.filter((r) => r.expected_profile_id === p.id).length,
    }))
    .filter((d) => d.n > 0);
  const total = Math.max(1, dist.reduce((a, b) => a + b.n, 0));

  const setDefault = async (id: string) => {
    try {
      await api.setDefault(id);
      await refresh();
      toast("已切换默认身份 · 点右上角「应用变更」即可写盘生效");
    } catch (e) {
      toast(errText(e));
    }
  };

  return (
    <>
      <div className="stat-grid">
        <div className="card stat">
          <div className="k">默认兜底身份</div>
          <div className="hero">
            {def ? (
              <Avatar color={def.color} initial={initialOf(def.label)} size="lg" />
            ) : (
              <div className="avatar lg" style={{ background: "#888" }}>
                ?
              </div>
            )}
            <div style={{ minWidth: 0 }}>
              <div className="nm">{def?.label ?? "未配置"}</div>
              <div className="em">{def?.user_email ?? "—"}</div>
            </div>
          </div>
          <select className="inp" value={def?.id ?? ""} onChange={(e) => setDefault(e.target.value)}>
            {store.profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label} · {p.user_email}
              </option>
            ))}
          </select>
          <div className="faint" style={{ fontSize: 11.5 }}>
            仅在仓库未命中任何规则时兜底生效
          </div>
        </div>

        <div className="card stat">
          <div className="k">已扫描仓库</div>
          <div className="v">
            {repos ? repos.length : "—"}
            <small>个</small>
          </div>
          <div className="muted" style={{ fontSize: 12 }}>
            {scanning
              ? "正在并发扫描本地仓库…"
              : `${okCount} 一致 · ${unbound.length} 未绑定 · ${unclaimed.length} 未认领`}
          </div>
          <div style={{ marginTop: "auto" }}>
            <Btn size="sm" onClick={() => go("repos", "all")}>
              查看全部仓库 →
            </Btn>
          </div>
        </div>

        <div className="card stat">
          <div className="k">健康检查</div>
          <div className="v" style={{ color: healthCount ? "var(--warn)" : "var(--ok)" }}>
            {healthCount}
            <small>{healthCount ? "项待处理" : "全部正常"}</small>
          </div>
          <div className="muted" style={{ fontSize: 12 }}>
            {bad.length} 身份不匹配 · {authWarns.length} 协议告警 · {badKeys.length} 密钥权限
          </div>
          <div style={{ marginTop: "auto", display: "flex", gap: 6 }}>
            {snap.pending_count > 0 ? (
              <Btn size="sm" kind="accent" onClick={onOpenApply}>
                应用 {snap.pending_count} 项改动
              </Btn>
            ) : bad.length > 0 ? (
              <Btn size="sm" kind="primary" onClick={() => go("repos", "mismatch")}>
                处理不匹配仓库
              </Btn>
            ) : (
              <Badge cls="ok">配置与仓库状态同步</Badge>
            )}
          </div>
        </div>
      </div>

      <SectionTitle
        right={
          <Btn size="sm" kind="ghost" onClick={onScan} disabled={scanning}>
            {scanning ? "扫描中…" : "重新扫描"}
          </Btn>
        }
      >
        健康检查
      </SectionTitle>
      <div className="card">
        {snap.pending_count > 0 && (
          <div className="check-row">
            <div className="check-ico warn">!</div>
            <div className="txt">
              <b>有 {snap.pending_count} 个配置文件等待写入磁盘</b>
              <span className="hint">应用后才会在终端与 IDE 的 Git 命令中生效</span>
            </div>
            <Btn size="sm" kind="accent" onClick={onOpenApply}>
              预览并应用
            </Btn>
          </div>
        )}

        {snap.conflicts.map((c, idx) => (
          <div className="check-row" key={idx}>
            <div className="check-ico bad">!</div>
            <div className="txt">
              <b>受控区块外存在覆盖冲突</b>
              <span className="hint">{c}</span>
            </div>
          </div>
        ))}

        {badKeys.map((k) => (
          <div className="check-row" key={k.path}>
            <div className="check-ico warn">!</div>
            <div className="txt">
              <b>
                {snap.platform === "windows"
                  ? `${k.name} 私钥访问权限过宽`
                  : `${k.name} 权限不是 600`}
              </b>
              <span className="hint">OpenSSH 要求私钥文件仅本人可读写，否则会被拒绝加载</span>
            </div>
            <Btn
              size="sm"
              onClick={async () => {
                try {
                  await api.fixKeyPermission(k.path);
                  toast(
                    snap.platform === "windows"
                      ? "已收紧私钥访问权限"
                      : "已修复权限为 600"
                  );
                  refresh();
                } catch (e) {
                  toast(errText(e));
                }
              }}
            >
              修复权限
            </Btn>
          </div>
        ))}

        {bad.length > 0 ? (
          <div className="check-row">
            <div className="check-ico bad">!</div>
            <div className="txt">
              <b>{bad.length} 个仓库当前身份与规则期望不符</b>
              <span className="hint mono">
                {bad
                  .slice(0, 3)
                  .map((r) => pathTail(r.path, 2))
                  .join("  ·  ")}
              </span>
            </div>
            <Btn size="sm" onClick={() => go("repos", "mismatch")}>
              去修正
            </Btn>
          </div>
        ) : (
          <div className="check-row">
            <div className="check-ico ok">✓</div>
            <div className="txt">
              <b>已扫描仓库的署名与规则一致</b>
              <span className="hint">未发现邮箱或用户名错配的仓库</span>
            </div>
          </div>
        )}

        {authWarns.length > 0 && (
          <div className="check-row">
            <div className="check-ico warn">!</div>
            <div className="txt">
              <b>{authWarns.length} 个仓库的远程协议与身份凭据不匹配</b>
              <span className="hint">{authWarns[0].auth_warning}</span>
            </div>
            <Btn size="sm" onClick={() => go("repos", "all")}>
              去检查
            </Btn>
          </div>
        )}

        <div className="check-row">
          <div className={`check-ico ${snap.credential_helper ? "ok" : "warn"}`}>
            {snap.credential_helper ? "✓" : "!"}
          </div>
          <div className="txt">
            <b>
              HTTPS 凭据助手：{snap.credential_helper ?? "未检测到"}
            </b>
            <span className="hint">
              {snap.credential_helper
                ? `HTTPS / HTTP 账号密码将按 (协议, 主机, 用户名) 三元组自动隔离保存于${credStoreShort(snap.platform)}`
                : snap.platform === "windows"
                  ? "建议在 ~/.gitconfig 配置 credential.helper = manager 以启用 Windows 凭据管理器自动记忆"
                  : "建议在 ~/.gitconfig 配置 credential.helper = osxkeychain 以启用钥匙串自动记忆"}
            </span>
          </div>
        </div>

        <div className="check-row">
          <div className={`check-ico ${snap.hasconfig ? "ok" : "warn"}`}>
            {snap.hasconfig ? "✓" : "!"}
          </div>
          <div className="txt">
            <b>
              {snap.git_version}
              {snap.hasconfig ? " · 支持按 remote URL 规则匹配" : " · 低于 2.36，仅支持目录规则"}
            </b>
            <span className="hint">
              {snap.hasconfig
                ? "已支持 hasconfig:remote.*.url，可按 GitHub / Gitee / GitLab / Bitbucket 地址分流"
                : "升级 Git 到 2.36+ 后即可按远程地址自动切换身份"}
            </span>
          </div>
        </div>

        <div className="check-row">
          <div className="check-ico ok">✓</div>
          <div className="txt">
            <b>检测到 {keys.length} 把本机 SSH 私钥</b>
            <span className="hint mono">
              {keys.map((k) => k.name).join(" · ") || "~/.ssh 下暂无私钥，可在「身份」页直接生成"}
            </span>
          </div>
        </div>
      </div>

      <SectionTitle>仓库身份分布（按规则归属）</SectionTitle>
      <div className="card bars">
        {dist.length === 0 && (
          <div className="muted" style={{ fontSize: 12.5 }}>
            还没有扫描到仓库，先去「设置」里添加一个扫描根目录吧。
          </div>
        )}
        {dist.map((d) => (
          <div className="bar-row" key={d.id}>
            <span
              style={{
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
                fontWeight: 550,
              }}
            >
              {d.label}
            </span>
            <div className="bar-track">
              <div
                className="bar-fill"
                style={{ width: `${(d.n / total) * 100}%`, background: d.color }}
              />
            </div>
            <span className="n">{d.n}</span>
          </div>
        ))}
      </div>
    </>
  );
}
