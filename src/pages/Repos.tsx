import { useEffect, useMemo, useState } from "react";
import { api, errText } from "../api";
import {
  Avatar,
  Badge,
  Btn,
  Empty,
  Icon,
  Modal,
  StatusDot,
  copyText,
  initialOf,
} from "../components/ui";
import { ensureSlash, lookupRepoTag, normPath, pathTail, prettyPath } from "../lib/path";
import { STATUS_META } from "../types";
import type { RepoEntry, RepoStatus, Store, Tag } from "../types";

const FILTERS: { key: "all" | RepoStatus; label: string }[] = [
  { key: "all", label: "全部" },
  { key: "mismatch", label: "不匹配" },
  { key: "unbound", label: "未绑定" },
  { key: "unclaimed", label: "未认领" },
  { key: "no_remote", label: "无远程" },
  { key: "ok", label: "一致" },
];

export default function Repos({
  store,
  repos,
  home,
  platform,
  initialFilter = "all",
  scanning,
  onScan,
  refresh,
  toast,
}: {
  store: Store;
  repos: RepoEntry[] | null;
  home: string;
  platform: string;
  initialFilter?: "all" | RepoStatus;
  scanning: boolean;
  onScan: () => void;
  refresh: () => void;
  toast: (m: string) => void;
}) {
  const [identityTab, setIdentityTab] = useState<string>("all");
  const [filter, setFilter] = useState<"all" | RepoStatus>(initialFilter);
  const [tagFilter, setTagFilter] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [fixing, setFixing] = useState<RepoEntry | null>(null);
  const [clearLocalOpt, setClearLocalOpt] = useState(true);
  const [applyNowOpt, setApplyNowOpt] = useState(true);
  const [busyFix, setBusyFix] = useState(false);
  const [showGuide, setShowGuide] = useState(false);
  const [detail, setDetail] = useState<RepoEntry | null>(null);
  const [confirmIgnore, setConfirmIgnore] = useState<RepoEntry | null>(null);

  useEffect(() => {
    setFilter(initialFilter);
  }, [initialFilter]);

  const tagById = (id: string): Tag | undefined => store.tags.find((t) => t.id === id);
  const tagOf = (repo: RepoEntry): Tag | undefined => {
    const id = lookupRepoTag(store.repo_tags, repo.path, home);
    return id ? tagById(id) : undefined;
  };
  // 展开 ~ 后再比对，避免规则页用 ~/... 建的单仓库绑定在仓库页认不出来
  const pinOf = (repo: RepoEntry) =>
    store.rules.find(
      (r) => r.kind === "repo_pin" && normPath(r.pattern, home) === normPath(repo.path, home)
    );

  const all = useMemo(() => repos ?? [], [repos]);

  const perIdentity = useMemo(() => {
    const c: Record<string, number> = {};
    all.forEach((r) => {
      c[r.expected_profile_id] = (c[r.expected_profile_id] ?? 0) + 1;
    });
    return c;
  }, [all]);

  const scoped = useMemo(
    () => (identityTab === "all" ? all : all.filter((r) => r.expected_profile_id === identityTab)),
    [all, identityTab]
  );

  const counts = useMemo(() => {
    const c: Record<string, number> = {};
    scoped.forEach((r) => {
      c[r.status] = (c[r.status] ?? 0) + 1;
    });
    return c;
  }, [scoped]);

  // 仅统计当前身份分组内可见仓库的标签数量（不再混入已忽略或其他分组）
  const tagCounts = useMemo(() => {
    const c: Record<string, number> = {};
    scoped.forEach((r) => {
      const id = lookupRepoTag(store.repo_tags, r.path, home);
      if (id) c[id] = (c[id] ?? 0) + 1;
    });
    return c;
  }, [scoped, store.repo_tags, home]);

  const rows = useMemo(() => {
    const q = search.trim().toLowerCase();
    return scoped.filter((r) => {
      if (filter !== "all" && r.status !== filter) return false;
      if (tagFilter && lookupRepoTag(store.repo_tags, r.path, home) !== tagFilter) return false;
      if (q) {
        const hay = `${r.path} ${r.remote ?? ""} ${r.current_email ?? ""} ${r.expected_label}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [scoped, filter, tagFilter, search, store.repo_tags, home]);

  const mismatchRows = useMemo(() => scoped.filter((r) => r.status === "mismatch"), [scoped]);

  const switchIdentity = (id: string) => {
    setIdentityTab(id);
    setFilter("all");
    setTagFilter(null);
  };

  const openFix = (repo: RepoEntry) => {
    setClearLocalOpt(true);
    setApplyNowOpt(true);
    setFixing(repo);
  };

  const doFix = async (repo: RepoEntry, profileId: string) => {
    setBusyFix(true);
    try {
      const res = await api.fixRepo(repo.path, profileId, {
        clearLocal: clearLocalOpt,
        applyNow: applyNowOpt,
      });
      await refresh();
      setFixing(null);
      setDetail(null);
      const name = pathTail(repo.path, 1);
      const parts = [`已绑定 ${name}`];
      if (res.cleared_local > 0) parts.push("已清除本地覆盖");
      if (applyNowOpt) parts.push("配置已写入生效");
      toast(parts.join(" · "));
      onScan();
    } catch (e) {
      toast(errText(e));
    } finally {
      setBusyFix(false);
    }
  };

  const batchFixMismatch = async () => {
    if (mismatchRows.length === 0) return;
    setBusyFix(true);
    try {
      const items = mismatchRows.map((r) => ({
        path: r.path,
        profile_id: r.expected_profile_id,
      }));
      const res = await api.batchFixRepos(items, { clearLocal: true, applyNow: true });
      await refresh();
      toast(
        `已批量修正 ${items.length} 个仓库${res.cleared_local ? `（清除 ${res.cleared_local} 处本地覆盖）` : ""}并写入配置`
      );
      onScan();
    } catch (e) {
      toast(errText(e));
    } finally {
      setBusyFix(false);
    }
  };

  const clearLocalOnly = async (repo: RepoEntry) => {
    try {
      const n = await api.clearLocalIdentity(repo.path);
      toast(n > 0 ? "已清除该仓库本地 .git/config 身份覆盖" : "本地配置里没有 user.* 覆盖");
      setDetail(null);
      onScan();
    } catch (e) {
      toast(errText(e));
    }
  };

  const unpin = async (repo: RepoEntry) => {
    const rule = pinOf(repo);
    if (!rule) return;
    try {
      await api.deleteRule(rule.id);
      await refresh();
      setFixing(null);
      setDetail(null);
      toast("已解除单仓库绑定 · 别忘了点「应用变更」");
      onScan();
    } catch (e) {
      toast(errText(e));
    }
  };

  const setTag = async (repo: RepoEntry, tagId: string | null) => {
    try {
      await api.setRepoTag(repo.path, tagId);
      refresh();
    } catch (e) {
      toast(errText(e));
    }
  };

  const tabProfile = store.profiles.find((p) => p.id === identityTab);

  return (
    <>
      <div className="tabs">
        <button
          className={`tab ${identityTab === "all" ? "active" : ""}`}
          onClick={() => switchIdentity("all")}
        >
          全部 <span className="tab-n">{all.length}</span>
        </button>
        {store.profiles.map((p) => (
          <button
            key={p.id}
            className={`tab ${identityTab === p.id ? "active" : ""}`}
            onClick={() => switchIdentity(p.id)}
            title={p.user_email}
          >
            <span className="tab-dot" style={{ background: p.color }} />
            {p.label}
            <span className="tab-n">{perIdentity[p.id] ?? 0}</span>
          </button>
        ))}
      </div>

      <div className="toolbar">
        {FILTERS.map((f) => {
          const n = f.key === "all" ? scoped.length : (counts[f.key] ?? 0);
          return (
            <Btn
              key={f.key}
              size="sm"
              kind={filter === f.key ? "primary" : "default"}
              onClick={() => setFilter(f.key)}
            >
              {f.label} {n > 0 && <span style={{ opacity: 0.72 }}>{n}</span>}
            </Btn>
          );
        })}
        <div style={{ flex: 1 }} />
        <div className="search-box">
          <Icon name="search" size={13} />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="搜索路径 / remote / 邮箱…"
          />
          {search && (
            <button onClick={() => setSearch("")} style={{ color: "var(--faint)", fontSize: 11 }}>
              ✕
            </button>
          )}
        </div>
        <Btn
          size="sm"
          kind={showGuide ? "primary" : "ghost"}
          onClick={() => setShowGuide((v) => !v)}
          title="查看各项状态与告警的含义说明"
        >
          <Icon name="help" size={13} /> 状态说明
        </Btn>
        {mismatchRows.length > 0 && (
          <Btn size="sm" kind="accent" disabled={busyFix} onClick={batchFixMismatch}>
            {busyFix ? <span className="spin" /> : `一键修正 ${mismatchRows.length} 个不匹配`}
          </Btn>
        )}
      </div>

      {showGuide && (
        <div className="guide-panel">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <span style={{ fontSize: 12.5, fontWeight: 660 }}>状态与提示含义说明</span>
            <Btn size="sm" kind="ghost" onClick={() => setShowGuide(false)}>
              收起
            </Btn>
          </div>
          <div className="guide-grid">
            <div className="guide-item">
              <StatusDot cls="ok" text="一致" />
              <span>当前生效的 <b>user.name / user.email</b> 与规则期望完全吻合。</span>
            </div>
            <div className="guide-item">
              <StatusDot cls="bad" text="不匹配" />
              <span>实际署名和规则期望不同（常见原因：刚改规则还没点「应用变更」、仓库本地覆盖了配置、或 user.name 不同）。</span>
            </div>
            <div className="guide-item">
              <StatusDot cls="warn" text="未绑定" />
              <span>没命中任何目录 / URL / 单仓库规则，当前走「默认兜底身份」。</span>
            </div>
            <div className="guide-item">
              <StatusDot cls="unk" text="未认领" />
              <span>当前邮箱不属于任何已创建的身份（或尚未设置邮箱），可点击「认领」归入对应身份。</span>
            </div>
            <div className="guide-item">
              <StatusDot cls="none" text="无远程" />
              <span>仓库还没有配置 remote 地址；若命中了目录规则且署名不对，仍会标为不匹配。</span>
            </div>
            <div className="guide-item">
              <Badge cls="warn">本地覆盖</Badge>
              <span>仓库自身的 <span className="mono">.git/config</span> 里硬写了 user.*，优先级高于全局规则，修正时勾选清除即可。</span>
            </div>
            <div className="guide-item">
              <Badge cls="warn">协议不匹配</Badge>
              <span>仓库远程协议（HTTPS / SSH）与该身份配置的凭据类型对不上，例如仓库用 HTTPS 但身份只配了 SSH Key；去「身份」页补上对应凭据即可。</span>
            </div>
          </div>
        </div>
      )}

      {store.tags.length > 0 && (
        <div
          style={{
            display: "flex",
            gap: 6,
            marginBottom: 14,
            flexWrap: "wrap",
            alignItems: "center",
          }}
        >
          <span className="faint" style={{ fontSize: 11 }}>
            标签
          </span>
          <button
            className={`badge ${tagFilter === null ? "prim" : ""}`}
            style={{ cursor: "pointer" }}
            onClick={() => setTagFilter(null)}
          >
            不限
          </button>
          {store.tags.map((t) => (
            <button
              key={t.id}
              className="badge"
              style={{
                cursor: "pointer",
                background:
                  tagFilter === t.id ? `color-mix(in srgb, ${t.color} 18%, transparent)` : undefined,
                color: tagFilter === t.id ? t.color : undefined,
                borderColor:
                  tagFilter === t.id ? `color-mix(in srgb, ${t.color} 40%, transparent)` : undefined,
              }}
              onClick={() => setTagFilter(tagFilter === t.id ? null : t.id)}
            >
              <span className="dot" style={{ background: t.color }} />
              {t.label}
              <span style={{ opacity: 0.6 }}>{tagCounts[t.id] ?? 0}</span>
            </button>
          ))}
        </div>
      )}

      {!repos && (
        <div className="card">
          <Empty
            title={scanning ? "正在并发扫描本地仓库…" : "尚未扫描"}
            hint={scanning ? "正在遍历扫描根目录下的 .git 仓库" : "点右上角「扫描仓库」开始"}
          />
        </div>
      )}

      {repos && rows.length === 0 && (
        <div className="card">
          <Empty
            title={
              identityTab === "all"
                ? "当前筛选下没有仓库"
                : `「${tabProfile?.label ?? ""}」下没有符合条件的仓库`
            }
            hint={
              search
                ? "试试清空搜索关键词"
                : "切换上方筛选，或在「设置」里添加更多扫描根目录"
            }
          />
        </div>
      )}

      {rows.length > 0 && (
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th style={{ width: "26%" }}>仓库</th>
                <th style={{ width: "23%" }}>远程地址</th>
                <th style={{ width: "13%" }}>当前生效</th>
                <th style={{ width: "18%" }}>期望身份 / 凭据</th>
                <th style={{ width: "10%" }}>状态</th>
                <th style={{ width: "10%", textAlign: "right" }}>操作</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => {
                const cur = store.profiles.find((p) => p.user_email === r.current_email);
                const exp = store.profiles.find((p) => p.id === r.expected_profile_id);
                const meta = STATUS_META[r.status];
                const pinned = !!pinOf(r);
                const needsFix =
                  r.status === "mismatch" || r.status === "unclaimed" || r.status === "unbound";
                const repoTag = tagOf(r);
                const nameDiffOnly =
                  r.status === "mismatch" &&
                  cur &&
                  exp &&
                  cur.id === exp.id &&
                  r.current_name &&
                  r.current_name !== r.expected_name;
                const statusHint =
                  r.status === "ok"
                    ? "当前署名与规则期望一致"
                    : r.status === "mismatch"
                      ? nameDiffOnly
                        ? `邮箱一致，但当前 user.name（${r.current_name}）与期望（${r.expected_name}）不同`
                        : `当前 ${r.current_email ?? "未设置"}，期望 ${r.expected_email}（若刚改完规则，请先点右上角「应用变更」）`
                      : r.status === "unbound"
                        ? "未命中任何规则，当前走默认兜底身份"
                        : r.status === "unclaimed"
                          ? "当前邮箱不属于任何已创建的身份"
                          : "仓库尚未配置 remote 地址";

                return (
                  <tr key={r.path} onClick={() => setDetail(r)} style={{ cursor: "pointer" }}>
                    <td>
                      <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
                        {repoTag && (
                          <span
                            className="tagpill"
                            style={{
                              background: `color-mix(in srgb, ${repoTag.color} 14%, transparent)`,
                              color: repoTag.color,
                              borderColor: `color-mix(in srgb, ${repoTag.color} 32%, transparent)`,
                            }}
                          >
                            {repoTag.label}
                          </span>
                        )}
                        <span
                          className="repo-path"
                          title={prettyPath(r.path, home)}
                          style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
                        >
                          {pathTail(r.path, 2)}
                        </span>
                        {pinned && (
                          <Badge cls="prim">固定</Badge>
                        )}
                        {r.has_local_override && (
                          <span title="该仓库本地 .git/config 硬写了 user.*，会覆盖全局规则">
                            <Badge cls="warn">本地覆盖</Badge>
                          </span>
                        )}
                      </div>
                    </td>
                    <td>
                      <div style={{ display: "flex", alignItems: "center", gap: 5, minWidth: 0 }}>
                        {r.remote_protocol && (
                          <Badge cls={r.remote_protocol === "ssh" ? "ok" : "info"}>
                            {r.remote_protocol.toUpperCase()}
                          </Badge>
                        )}
                        <span className="repo-remote" title={r.remote ?? undefined}>
                          {r.remote ?? "—"}
                        </span>
                      </div>
                    </td>
                    <td>
                      {cur ? (
                        <div style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
                          <span className="id-cell" title={`${r.current_name ?? ""} <${r.current_email ?? ""}>`}>
                            <Avatar color={cur.color} initial={initialOf(cur.label)} size="sm" />
                            <span className="id-cell-name">{cur.label}</span>
                          </span>
                          {nameDiffOnly && (
                            <span
                              className="faint"
                              style={{ fontSize: 10.5, paddingLeft: 29, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}
                              title={`当前 user.name = ${r.current_name}，期望 ${r.expected_name}`}
                            >
                              name 不同
                            </span>
                          )}
                        </div>
                      ) : r.current_email ? (
                        <span
                          className="mono faint"
                          style={{ fontSize: 11, display: "block", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}
                          title={r.current_email}
                        >
                          {r.current_email}
                        </span>
                      ) : (
                        <span className="faint">—</span>
                      )}
                    </td>
                    <td>
                      {exp ? (
                        <div style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
                          <span className="id-cell" title={`${exp.label} · ${exp.user_email}`}>
                            <Avatar color={exp.color} initial={initialOf(exp.label)} size="sm" />
                            <span className="id-cell-name">{exp.label}</span>
                          </span>
                          {r.expected_auth_summary && (
                            <span
                              className="mono faint"
                              style={{ fontSize: 10.5, paddingLeft: 29, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}
                              title={r.expected_auth_summary}
                            >
                              {r.expected_auth_summary}
                            </span>
                          )}
                          {r.auth_warning && (
                            <span
                              style={{ fontSize: 10.5, color: "var(--warn)", paddingLeft: 29, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}
                              title={r.auth_warning}
                            >
                              ⚠ 协议不匹配
                            </span>
                          )}
                        </div>
                      ) : (
                        <span className="faint">—</span>
                      )}
                    </td>
                    <td title={statusHint}>
                      <StatusDot cls={meta.cls} text={meta.text} />
                    </td>
                    <td
                      onClick={(e) => e.stopPropagation()}
                      style={{ whiteSpace: "nowrap", textAlign: "right" }}
                    >
                      {needsFix ? (
                        <Btn size="sm" kind="primary" onClick={() => openFix(r)}>
                          {r.status === "unclaimed" ? "认领" : "修正"}
                        </Btn>
                      ) : pinned ? (
                        <Btn size="sm" kind="ghost" onClick={() => openFix(r)}>
                          更换
                        </Btn>
                      ) : (
                        <Btn size="sm" kind="ghost" onClick={() => setDetail(r)}>
                          详情
                        </Btn>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {/* 仓库详情 */}
      {detail && (
        <Modal
          title="仓库体检详情"
          width={620}
          onClose={() => setDetail(null)}
          footer={
            <>
              <Btn onClick={() => setDetail(null)}>关闭</Btn>
              {pinOf(detail) ? (
                <>
                  <Btn kind="danger" onClick={() => unpin(detail)}>
                    解除单仓库绑定
                  </Btn>
                  <Btn kind="primary" onClick={() => openFix(detail)}>
                    更换绑定身份
                  </Btn>
                </>
              ) : (
                <Btn kind="primary" onClick={() => openFix(detail)}>
                  绑定/修正身份
                </Btn>
              )}
            </>
          }
        >
          <div className="form">
            <div className="kv">
              <span className="k">本地路径</span>
              <span className="v">{prettyPath(detail.path, home)}</span>
            </div>
            <div className="kv">
              <span className="k">远程地址</span>
              <span className="v">{detail.remote ?? "（无 remote）"}</span>
            </div>
            <div className="kv">
              <span className="k">当前署名</span>
              <span className="v">
                {detail.current_name ?? "—"} &lt;{detail.current_email ?? "—"}&gt;
              </span>
            </div>
            <div className="kv">
              <span className="k">生效来源</span>
              <span className="v">
                {detail.current_source ?? "—"}
                {detail.current_scope && (
                  <Badge cls={detail.has_local_override ? "warn" : ""} >
                    {detail.current_scope}
                  </Badge>
                )}
              </span>
            </div>
            <div className="kv">
              <span className="k">规则期望</span>
              <span className="v">
                {detail.expected_label} · {detail.expected_name} &lt;{detail.expected_email}&gt;
                {detail.expected_auth_summary ? `（${detail.expected_auth_summary}）` : ""}
              </span>
            </div>

            {detail.has_local_override && (
              <div className="verdict warn">
                <div style={{ flex: 1 }}>
                  <b>检测到仓库本地 .git/config 硬写了 user.* 配置。</b>
                  在 Git 中本地配置优先级高于全局 <span className="mono">includeIf</span>，不清除的话全局规则无法覆盖它。
                  <div style={{ marginTop: 8 }}>
                    <Btn size="sm" kind="primary" onClick={() => clearLocalOnly(detail)}>
                      清除本地覆盖，恢复按规则生效
                    </Btn>
                  </div>
                </div>
              </div>
            )}

            {detail.auth_warning && (
              <div className="verdict warn">
                <div>
                  <b>凭据协议提醒：</b>
                  {detail.auth_warning}
                </div>
              </div>
            )}

            <div>
              <div style={{ fontSize: 12, color: "var(--muted)", marginBottom: 6 }}>分类标签</div>
              {store.tags.length === 0 ? (
                <div className="muted" style={{ fontSize: 12 }}>
                  去「设置 → 标签」添加分类标签（如 工作 / 个人 / 开源）。
                </div>
              ) : (
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  {store.tags.map((t) => {
                    const on = lookupRepoTag(store.repo_tags, detail.path, home) === t.id;
                    return (
                      <button
                        key={t.id}
                        onClick={() => setTag(detail, on ? null : t.id)}
                        className="badge"
                        style={{
                          cursor: "pointer",
                          padding: "3px 9px",
                          fontSize: 11.5,
                          background: on
                            ? `color-mix(in srgb, ${t.color} 18%, transparent)`
                            : undefined,
                          color: on ? t.color : undefined,
                          borderColor: on
                            ? `color-mix(in srgb, ${t.color} 45%, transparent)`
                            : undefined,
                        }}
                      >
                        <span className="dot" style={{ background: t.color }} />
                        {t.label}
                        {on && " ✓"}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            <div>
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  marginBottom: 5,
                }}
              >
                <span style={{ fontSize: 12, color: "var(--muted)" }}>在终端中自行核对</span>
                <Btn
                  size="sm"
                  kind="ghost"
                  onClick={() =>
                    copyText(
                      `git -C "${detail.path}" config --show-scope --show-origin --get user.email`,
                      toast
                    )
                  }
                >
                  <Icon name="copy" size={12} /> 复制命令
                </Btn>
              </div>
              <div className="code">
                {`git -C "${detail.path}" config --show-scope --show-origin --get user.email`}
              </div>
            </div>

            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 10,
                borderTop: "1px solid var(--border)",
                paddingTop: 12,
              }}
            >
              <span className="muted" style={{ fontSize: 11.5 }}>
                移出管理只隐藏扫描显示，<b>不会删除磁盘上的任何文件</b>，随时可在设置恢复。
              </span>
              <Btn size="sm" kind="danger" onClick={() => setConfirmIgnore(detail)}>
                移出管理
              </Btn>
            </div>
          </div>
        </Modal>
      )}

      {/* 绑定 / 修正身份 */}
      {fixing && (
        <Modal
          title={pinOf(fixing) ? "更换该仓库绑定的身份" : "为这个仓库选择正确身份"}
          width={540}
          onClose={() => setFixing(null)}
          footer={
            <>
              {pinOf(fixing) && (
                <Btn kind="danger" onClick={() => unpin(fixing)}>
                  解除绑定
                </Btn>
              )}
              <div style={{ flex: 1 }} />
              <Btn onClick={() => setFixing(null)}>取消</Btn>
            </>
          }
        >
          <div className="muted" style={{ fontSize: 12.5, marginBottom: 12 }}>
            将置顶一条{" "}
            <span className="mono">
              {platform === "windows" ? "gitdir/i:" : "gitdir:"}
              {ensureSlash(prettyPath(fixing.path, home))}
            </span>{" "}
            单仓库规则，只影响这一个仓库。
          </div>

          <div
            style={{
              display: "flex",
              flexDirection: "column",
              gap: 7,
              padding: "10px 12px",
              borderRadius: 8,
              background: "var(--panel2)",
              marginBottom: 12,
              fontSize: 12,
            }}
          >
            <label style={{ display: "flex", gap: 7, alignItems: "center", cursor: "pointer" }}>
              <input
                type="checkbox"
                checked={clearLocalOpt}
                onChange={(e) => setClearLocalOpt(e.target.checked)}
              />
              同时清除该仓库本地 <span className="mono">.git/config</span> 的 user.name / user.email（避免本地覆盖规则）
            </label>
            <label style={{ display: "flex", gap: 7, alignItems: "center", cursor: "pointer" }}>
              <input
                type="checkbox"
                checked={applyNowOpt}
                onChange={(e) => setApplyNowOpt(e.target.checked)}
              />
              保存后立即写入 <span className="mono">~/.gitconfig</span> 并重新扫描验证
            </label>
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 7 }}>
            {store.profiles
              .slice()
              .sort((a, b) =>
                a.id === fixing.expected_profile_id ? -1 : b.id === fixing.expected_profile_id ? 1 : 0
              )
              .map((p) => {
                const isCur = pinOf(fixing)?.profile_id === p.id;
                return (
                  <button
                    key={p.id}
                    className="card"
                    disabled={busyFix}
                    style={{
                      padding: 11,
                      display: "flex",
                      alignItems: "center",
                      gap: 11,
                      textAlign: "left",
                    }}
                    onClick={() => doFix(fixing, p.id)}
                  >
                    <Avatar color={p.color} initial={initialOf(p.label)} />
                    <div style={{ flex: 1 }}>
                      <div style={{ fontSize: 13, fontWeight: 620, display: "flex", gap: 6, alignItems: "center" }}>
                        {p.label}
                        {isCur && <Badge cls="prim">当前绑定</Badge>}
                        {!isCur && p.id === fixing.expected_profile_id && <Badge>规则推断</Badge>}
                      </div>
                      <div className="mono muted" style={{ fontSize: 11.5 }}>
                        {p.user_name} &lt;{p.user_email}&gt;
                      </div>
                    </div>
                    <span className="faint" style={{ fontSize: 12 }}>
                      {busyFix ? <span className="spin" /> : isCur ? "应用 →" : "选择 →"}
                    </span>
                  </button>
                );
              })}
          </div>
        </Modal>
      )}

      {confirmIgnore && (
        <Modal
          title="移出管理？"
          onClose={() => setConfirmIgnore(null)}
          footer={
            <>
              <Btn onClick={() => setConfirmIgnore(null)}>取消</Btn>
              <Btn
                kind="danger"
                onClick={async () => {
                  try {
                    await api.ignoreRepo(confirmIgnore.path);
                    await refresh();
                    setConfirmIgnore(null);
                    setDetail(null);
                    toast("已移出管理 · 磁盘文件未动");
                    onScan();
                  } catch (e) {
                    toast(errText(e));
                  }
                }}
              >
                确认移出
              </Btn>
            </>
          }
        >
          <div style={{ fontSize: 13, lineHeight: 1.7 }}>
            <div className="mono" style={{ fontSize: 12, marginBottom: 8, wordBreak: "break-all" }}>
              {confirmIgnore.path}
            </div>
            移出后仅不再扫描与显示，不删除文件夹，也不改动任何 Git 配置；随时可以在「设置」里恢复。
          </div>
        </Modal>
      )}
    </>
  );
}
