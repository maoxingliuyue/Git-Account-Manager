import { useCallback, useEffect, useState } from "react";
import { api, errText } from "./api";
import ApplyModal from "./components/ApplyModal";
import { Avatar, Btn, Icon, LogoMark, initialOf } from "./components/ui";
import { applyTheme, loadAppearance, loadTheme, THEMES } from "./lib/theme";
import type { AppearanceMode, ThemeId } from "./lib/theme";
import type { KeyInfo, RepoEntry, RepoStatus, Snapshot, Store } from "./types";
import Dashboard from "./pages/Dashboard";
import Profiles from "./pages/Profiles";
import Rules from "./pages/Rules";
import Repos from "./pages/Repos";
import Resolver from "./pages/Resolver";
import Settings from "./pages/Settings";

export type PageKey = "dashboard" | "profiles" | "rules" | "repos" | "resolver" | "settings";

const NAV: { key: PageKey; label: string; icon: string; title: string; sub: string }[] = [
  { key: "dashboard", label: "总览", icon: "dash", title: "总览", sub: "全局默认身份、健康检查与仓库分布" },
  { key: "profiles", label: "身份", icon: "user", title: "身份", sub: "统一管理署名、HTTPS 系统凭据与 SSH Key" },
  { key: "rules", label: "绑定规则", icon: "rules", title: "绑定规则", sub: "越靠上优先级越高，自动匹配目录与远程地址" },
  { key: "repos", label: "仓库", icon: "repo", title: "仓库", sub: "体检本地仓库真实生效的署名与协议凭据" },
  { key: "resolver", label: "预演", icon: "play", title: "预演", sub: "提交或克隆前，先看 Git 实际会用哪个身份" },
  { key: "settings", label: "设置", icon: "set", title: "设置", sub: "扫描目录、分类标签、配置写盘与备份回滚" },
];

export default function App() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [keys, setKeys] = useState<KeyInfo[]>([]);
  const [repos, setRepos] = useState<RepoEntry[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [page, setPage] = useState<PageKey>("dashboard");
  const [repoFilterPreset, setRepoFilterPreset] = useState<"all" | RepoStatus>("all");
  const [applyOpen, setApplyOpen] = useState(false);
  const [toasts, setToasts] = useState<{ id: number; msg: string }[]>([]);
  const [newProfileTick, setNewProfileTick] = useState(0);
  const [newRuleTick, setNewRuleTick] = useState(0);
  const [theme, setTheme] = useState<ThemeId>(() => loadTheme());
  const [appearance, setAppearance] = useState<AppearanceMode>(() => loadAppearance());

  const toast = useCallback((msg: string) => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, msg }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 3200);
  }, []);

  const updateTheme = useCallback((nextTheme: ThemeId, nextAppearance: AppearanceMode) => {
    setTheme(nextTheme);
    setAppearance(nextAppearance);
    applyTheme(nextTheme, nextAppearance, true);
  }, []);

  const cycleTheme = useCallback(() => {
    const idx = THEMES.findIndex((t) => t.id === theme);
    const next = THEMES[(idx + 1) % THEMES.length];
    updateTheme(next.id, appearance);
    toast(`已切换主题：${next.name}`);
  }, [theme, appearance, updateTheme, toast]);

  const refresh = useCallback(async () => {
    try {
      const [s, k] = await Promise.all([api.snapshot(), api.listKeys()]);
      setSnap(s);
      setKeys(k);
      return s;
    } catch (e) {
      toast("读取状态失败：" + errText(e));
      return null;
    }
  }, [toast]);

  const scan = useCallback(async () => {
    setScanning(true);
    try {
      const r = await api.scanRepos();
      setRepos(r);
      const bad = r.filter((x) => x.status === "mismatch").length;
      toast(`扫描完成 · ${r.length} 个仓库${bad ? `，${bad} 个不匹配` : ""}`);
    } catch (e) {
      toast("扫描失败：" + errText(e));
    } finally {
      setScanning(false);
    }
  }, [toast]);

  const onConfigApplied = useCallback(async () => {
    await refresh();
    await scan();
  }, [refresh, scan]);

  const goPage = useCallback((p: PageKey, preset?: "all" | RepoStatus) => {
    if (p === "repos" && preset) {
      setRepoFilterPreset(preset);
    }
    setPage(p);
  }, []);

  useEffect(() => {
    refresh().then((s) => {
      if (s) scan();
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!snap) {
    return (
      <div style={{ display: "grid", placeItems: "center", height: "100vh", color: "var(--muted)" }}>
        <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
          <span className="spin" /> 正在读取本机 Git 配置…
        </div>
      </div>
    );
  }

  const store: Store = snap.store;
  const meta = NAV.find((n) => n.key === page)!;
  const def = store.profiles.find((p) => p.is_default) ?? store.profiles[0];
  const pending = snap.pending_count;
  const badRepoCount = (repos ?? []).filter((r) => r.status === "mismatch").length;

  const actions = () => {
    return (
      <>
        {(page === "dashboard" || page === "repos") && (
          <Btn onClick={scan} disabled={scanning}>
            {scanning ? <span className="spin" /> : <Icon name="scan" />} 扫描仓库
          </Btn>
        )}
        {page === "profiles" && (
          <Btn kind="primary" onClick={() => setNewProfileTick((t) => t + 1)}>
            <Icon name="plus" /> 新建身份
          </Btn>
        )}
        {page === "rules" && (
          <Btn kind="primary" onClick={() => setNewRuleTick((t) => t + 1)}>
            <Icon name="plus" /> 新建规则
          </Btn>
        )}
        <Btn
          kind={pending > 0 ? "accent" : "default"}
          onClick={() => setApplyOpen(true)}
          title="预览差异并将配置写入 ~/.gitconfig 与 ~/.ssh/gam/"
        >
          <Icon name="apply" />
          {pending > 0 ? `应用变更 (${pending})` : "配置已同步"}
        </Btn>
      </>
    );
  };

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand" data-tauri-drag-region>
          <div className="logo">
            <LogoMark size={32} />
          </div>
          <div className="brand-txt">
            <b>Git 账号管理器</b>
            <span>多身份 · 凭据路由</span>
          </div>
        </div>

        <div className="nav-label">工作区</div>
        {NAV.slice(0, 5).map((n) => (
          <button
            key={n.key}
            className={`nav-item ${page === n.key ? "active" : ""}`}
            onClick={() => goPage(n.key)}
          >
            <Icon name={n.icon} />
            <span>{n.label}</span>
            {n.key === "profiles" && <span className="nav-count">{store.profiles.length}</span>}
            {n.key === "rules" && (
              <span className="nav-count">{store.rules.filter((r) => r.enabled).length}</span>
            )}
            {n.key === "repos" && repos && (
              <span
                className="nav-count"
                style={
                  badRepoCount > 0
                    ? { background: "var(--bad-soft)", color: "var(--bad)", fontWeight: 700 }
                    : undefined
                }
              >
                {badRepoCount > 0 ? `${badRepoCount}!` : repos.length}
              </span>
            )}
          </button>
        ))}

        <div className="nav-label">系统</div>
        <button
          className={`nav-item ${page === "settings" ? "active" : ""}`}
          onClick={() => goPage("settings")}
        >
          <Icon name="set" />
          <span>设置</span>
          {pending > 0 && <span className="nav-badge-dot" title={`${pending} 个文件待应用`} />}
        </button>
        <button
          className="nav-item"
          onClick={cycleTheme}
          title="点击快速切换配色主题，更多外观选项见「设置」"
        >
          <Icon name="palette" />
          <span>主题 · {THEMES.find((t) => t.id === theme)?.name}</span>
        </button>

        <div className="side-foot">
          <div className="lbl">默认兜底身份</div>
          <button className="mini" onClick={() => goPage("profiles")}>
            {def ? (
              <Avatar color={def.color} initial={initialOf(def.label)} size="sm" />
            ) : (
              <div className="avatar sm" style={{ background: "#888" }}>
                ?
              </div>
            )}
            <div style={{ minWidth: 0 }}>
              <div className="nm">{def?.label ?? "未配置"}</div>
              <div className="em">{def?.user_email ?? "—"}</div>
            </div>
          </button>
        </div>
      </aside>

      <main className="main">
        <header className="topbar" data-tauri-drag-region>
          <div className="topbar-title" data-tauri-drag-region>
            <h1>{meta.title}</h1>
            <span className="sub">{meta.sub}</span>
          </div>
          <div className="top-actions">{actions()}</div>
        </header>

        {pending > 0 && (
          <div className="pending-bar">
            <div className="pending-bar-left">
              <span className="pending-dot" />
              <span>
                有 <b>{pending}</b> 个配置文件尚未写入磁盘，当前修改还未对终端里的 <span className="mono">git</span> 生效。
              </span>
            </div>
            <div className="pending-bar-actions">
              <Btn size="sm" kind="accent" onClick={() => setApplyOpen(true)}>
                预览并立即应用
              </Btn>
            </div>
          </div>
        )}

        {snap.conflicts.length > 0 && (
          <div className="pending-bar conflict">
            <div className="pending-bar-left">
              <span className="pending-dot" />
              <span>{snap.conflicts[0]}</span>
            </div>
            <div className="pending-bar-actions">
              <Btn size="sm" onClick={() => setApplyOpen(true)}>
                查看详情
              </Btn>
            </div>
          </div>
        )}

        <div className="content">
          <div className="content-inner">
            {page === "dashboard" && (
              <Dashboard
                store={store}
                repos={repos}
                keys={keys}
                snap={snap}
                scanning={scanning}
                onScan={scan}
                onOpenApply={() => setApplyOpen(true)}
                toast={toast}
                go={goPage}
                refresh={refresh}
              />
            )}
            {page === "profiles" && (
              <Profiles
                store={store}
                keys={keys}
                home={snap.home}
                platform={snap.platform}
                refresh={refresh}
                toast={toast}
                createTick={newProfileTick}
              />
            )}
            {page === "rules" && (
              <Rules
                store={store}
                repos={repos}
                home={snap.home}
                platform={snap.platform}
                hasconfig={snap.hasconfig}
                refresh={refresh}
                toast={toast}
                createTick={newRuleTick}
              />
            )}
            {page === "repos" && (
              <Repos
                store={store}
                repos={repos}
                home={snap.home}
                platform={snap.platform}
                initialFilter={repoFilterPreset}
                scanning={scanning}
                onScan={scan}
                refresh={refresh}
                toast={toast}
              />
            )}
            {page === "resolver" && (
              <Resolver
                store={store}
                home={snap.home}
                platform={snap.platform}
                toast={toast}
                onRefresh={() => {
                  refresh();
                  scan();
                }}
              />
            )}
            {page === "settings" && (
              <Settings
                snap={snap}
                theme={theme}
                appearance={appearance}
                onChangeTheme={updateTheme}
                refresh={refresh}
                onScan={scan}
                onOpenApply={() => setApplyOpen(true)}
                toast={toast}
              />
            )}
          </div>
        </div>
      </main>

      {applyOpen && (
        <ApplyModal
          onClose={() => setApplyOpen(false)}
          onApplied={onConfigApplied}
          toast={toast}
        />
      )}

      <div className="toasts">
        {toasts.map((t) => (
          <div className="toast" key={t.id}>
            {t.msg}
          </div>
        ))}
      </div>
    </div>
  );
}
