import { useEffect, useState } from "react";
import { api, errText } from "../api";
import { Badge, Btn, Field, Modal, SectionTitle, copyText } from "../components/ui";
import { credStoreShort, joinPath, pickFolder, prettyPath } from "../lib/path";
import { resolveMode, THEMES } from "../lib/theme";
import type { AppearanceMode, ThemeId } from "../lib/theme";
import type { Snapshot, Tag } from "../types";

const TAG_COLORS = ["#d94b27", "#0f766e", "#1d4ed8", "#7c3aed", "#b45309", "#3f3f46"];

function formatBackupTime(id: string): string {
  const num = Number(id.split("_")[0]);
  if (!Number.isFinite(num) || num <= 0) return id;
  // 兼容旧版秒级时间戳（10位）与新版毫秒级时间戳（13位）
  const ms = num < 10_000_000_000 ? num * 1000 : num;
  const d = new Date(ms);
  return d.toLocaleString(undefined, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export default function Settings({
  snap,
  theme,
  appearance,
  onChangeTheme,
  refresh,
  onScan,
  onOpenApply,
  toast,
}: {
  snap: Snapshot;
  theme: ThemeId;
  appearance: AppearanceMode;
  onChangeTheme: (t: ThemeId, a: AppearanceMode) => void;
  refresh: () => void;
  onScan: () => void;
  onOpenApply: () => void;
  toast: (m: string) => void;
}) {
  const [backups, setBackups] = useState<string[]>([]);
  const [rootDraft, setRootDraft] = useState("");
  const [json, setJson] = useState("");
  const [jsonMode, setJsonMode] = useState<"export" | "import" | null>(null);
  const [tagLabel, setTagLabel] = useState("");
  const [tagColor, setTagColor] = useState(TAG_COLORS[0]);
  const [rollingBack, setRollingBack] = useState<string | null>(null);

  const loadBackups = async () => {
    try {
      setBackups(await api.listBackups());
    } catch {
      /* ignore */
    }
  };

  useEffect(() => {
    loadBackups();
  }, [snap.pending_count]);

  const saveRoots = async (roots: string[]) => {
    try {
      await api.updateSettings({ ...snap.store.settings, scan_roots: roots });
      await refresh();
      toast("扫描根目录已更新");
    } catch (e) {
      toast(errText(e));
    }
  };

  const addRoot = () => {
    const val = rootDraft.trim();
    if (!val) return;
    if (snap.store.settings.scan_roots.includes(val)) {
      toast("该扫描根目录已存在");
      return;
    }
    saveRoots([...snap.store.settings.scan_roots, val]);
    setRootDraft("");
  };

  const addTag = async () => {
    const label = tagLabel.trim();
    if (!label) return;
    if (snap.store.tags.some((t) => t.label === label)) {
      toast("这个标签已存在");
      return;
    }
    try {
      await api.saveTag({ id: "", label, color: tagColor });
      refresh();
      setTagLabel("");
      toast(`已添加标签「${label}」`);
    } catch (e) {
      toast(errText(e));
    }
  };

  const delTag = async (t: Tag) => {
    try {
      await api.deleteTag(t.id);
      refresh();
      toast("已删除标签并清理仓库关联");
    } catch (e) {
      toast(errText(e));
    }
  };

  const seedTags = async () => {
    const seeds: Tag[] = [
      { id: "", label: "工作", color: "#d94b27" },
      { id: "", label: "个人", color: "#0f766e" },
      { id: "", label: "开源", color: "#1d4ed8" },
    ];
    try {
      for (const t of seeds) await api.saveTag(t);
      refresh();
      toast("已创建 工作 / 个人 / 开源");
    } catch (e) {
      toast(errText(e));
    }
  };

  const doRollback = async (b: string) => {
    setRollingBack(b);
    try {
      const n = await api.rollback(b);
      toast(`已回滚 ${n} 个文件到备份状态`);
      await refresh();
      await loadBackups();
      onScan();
    } catch (e) {
      toast("回滚失败：" + errText(e));
    } finally {
      setRollingBack(null);
    }
  };

  const isDarkPreview = resolveMode(appearance) === "dark";

  return (
    <>
      <SectionTitle>外观与主题</SectionTitle>
      <div className="card">
        <div className="set-row">
          <div>
            <div className="t">明暗模式</div>
            <div className="d">支持跟随系统自动切换，或固定浅色 / 深色</div>
          </div>
          <div className="ctl">
            <div className="seg">
              {(
                [
                  ["system", "跟随系统"],
                  ["light", "浅色"],
                  ["dark", "深色"],
                ] as [AppearanceMode, string][]
              ).map(([m, label]) => (
                <button
                  key={m}
                  className={appearance === m ? "active" : ""}
                  onClick={() => onChangeTheme(theme, m)}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="set-row" style={{ alignItems: "flex-start" }}>
          <div style={{ flex: 1 }}>
            <div className="t">配色主题（{THEMES.length} 套可选，含液态玻璃）</div>
            <div className="d">支持丝滑渐变过渡，也可以在左侧栏点「主题」一键轮换</div>
            <div className="theme-grid">
              {THEMES.map((t) => {
                const [bg, side, accent] = isDarkPreview ? t.darkSwatches : t.lightSwatches;
                const active = theme === t.id;
                return (
                  <button
                    key={t.id}
                    className={`theme-card ${active ? "active" : ""} ${t.isGlass ? "is-glass" : ""}`}
                    onClick={() => {
                      onChangeTheme(t.id, appearance);
                      toast(`已切换主题：${t.name}`);
                    }}
                  >
                    <div
                      className="theme-preview"
                      style={{
                        background: t.isGlass
                          ? isDarkPreview
                            ? "linear-gradient(135deg, #0d1b38, #1a1740 52%, #0a2a3b)"
                            : "linear-gradient(135deg, #dbeeff, #ece6ff 52%, #d4f7f2)"
                          : bg,
                      }}
                    >
                      <div
                        className="theme-preview-side"
                        style={{
                          background: t.isGlass
                            ? isDarkPreview
                              ? "rgba(255,255,255,0.08)"
                              : "rgba(255,255,255,0.58)"
                            : side,
                        }}
                      >
                        <span
                          style={{
                            width: "75%",
                            height: 4,
                            borderRadius: 99,
                            background: accent,
                            opacity: 0.9,
                          }}
                        />
                        <span
                          style={{
                            width: "55%",
                            height: 4,
                            borderRadius: 99,
                            background: isDarkPreview
                              ? "rgba(255,255,255,0.22)"
                              : "rgba(0,0,0,0.16)",
                          }}
                        />
                      </div>
                      <div className="theme-preview-main">
                        <span className="theme-preview-pill" style={{ background: accent }} />
                      </div>
                    </div>
                    <div className="t-nm">
                      <span>{t.name}</span>
                      {active && <Badge cls="prim">当前</Badge>}
                    </div>
                    <div className="t-ds">{t.desc}</div>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </div>

      <SectionTitle>仓库扫描</SectionTitle>
      <div className="card">
        <div className="set-row" style={{ alignItems: "flex-start" }}>
          <div style={{ flex: 1 }}>
            <div className="t">扫描根目录</div>
            <div className="d">
              并发遍历这些目录下的 .git 仓库（深度 5，自动跳过 node_modules / target / .venv / 隐藏目录）
            </div>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 10 }}>
              {snap.store.settings.scan_roots.length === 0 && (
                <span className="faint" style={{ fontSize: 12 }}>
                  还没有配置扫描根目录
                </span>
              )}
              {snap.store.settings.scan_roots.map((r) => (
                <span key={r} className="badge" style={{ padding: "3px 9px" }}>
                  <span className="mono">{r}</span>
                  <button
                    style={{ marginLeft: 5, color: "var(--faint)" }}
                    onClick={() =>
                      saveRoots(snap.store.settings.scan_roots.filter((x) => x !== r))
                    }
                  >
                    ✕
                  </button>
                </span>
              ))}
            </div>
            <div style={{ display: "flex", gap: 6, marginTop: 10 }}>
              <input
                className="inp mono"
                style={{ width: 250 }}
                placeholder="~/code"
                value={rootDraft}
                onChange={(e) => setRootDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") addRoot();
                }}
              />
              <Btn
                size="sm"
                className="field-btn"
                onClick={async () => {
                  const dir = await pickFolder("选择要扫描的文件夹");
                  if (dir) setRootDraft(prettyPath(dir, snap.home));
                }}
              >
                选择目录…
              </Btn>
              <Btn size="sm" className="field-btn" kind="primary" onClick={addRoot}>
                添加
              </Btn>
            </div>
          </div>
        </div>
      </div>

      {snap.store.ignored_repos.length > 0 && (
        <>
          <SectionTitle>已移出管理的仓库（{snap.store.ignored_repos.length}）</SectionTitle>
          <div className="card">
            {snap.store.ignored_repos.map((p) => (
              <div className="set-row" key={p}>
                <div style={{ minWidth: 0 }}>
                  <div className="mono" style={{ fontSize: 12 }}>
                    {prettyPath(p, snap.home)}
                  </div>
                  <div className="d">不参与扫描与体检，磁盘文件未改动</div>
                </div>
                <div className="ctl">
                  <Btn
                    size="sm"
                    onClick={async () => {
                      try {
                        await api.unignoreRepo(p);
                        await refresh();
                        toast("已恢复，正在重新扫描");
                        onScan();
                      } catch (e) {
                        toast(errText(e));
                      }
                    }}
                  >
                    恢复管理
                  </Btn>
                </div>
              </div>
            ))}
          </div>
        </>
      )}

      <SectionTitle>分类标签</SectionTitle>
      <div className="card">
        <div className="set-row" style={{ alignItems: "flex-start" }}>
          <div style={{ flex: 1 }}>
            <div className="t">仓库分类标签</div>
            <div className="d">
              仅用于仓库页分组筛选，<b>绝不参与 Git 身份解析</b>。
            </div>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 10 }}>
              {snap.store.tags.length === 0 && (
                <span className="faint" style={{ fontSize: 12 }}>
                  还没有标签
                </span>
              )}
              {snap.store.tags.map((t) => (
                <span key={t.id} className="badge" style={{ padding: "3px 9px" }}>
                  <span className="dot" style={{ background: t.color }} />
                  {t.label}
                  <button
                    style={{ marginLeft: 5, color: "var(--faint)" }}
                    title="删除"
                    onClick={() => delTag(t)}
                  >
                    ✕
                  </button>
                </span>
              ))}
            </div>

            <div
              style={{
                display: "flex",
                gap: 8,
                marginTop: 10,
                alignItems: "center",
                flexWrap: "wrap",
              }}
            >
              <input
                className="inp"
                style={{ width: 160 }}
                placeholder="新标签，如 工作"
                value={tagLabel}
                onChange={(e) => setTagLabel(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") addTag();
                }}
              />
              <div style={{ display: "flex", gap: 6 }}>
                {TAG_COLORS.map((c) => (
                  <button
                    key={c}
                    onClick={() => setTagColor(c)}
                    style={{
                      width: 18,
                      height: 18,
                      borderRadius: 5,
                      background: c,
                      outline: tagColor === c ? "2px solid var(--fg)" : "none",
                      outlineOffset: 2,
                    }}
                  />
                ))}
              </div>
              <Btn size="sm" onClick={addTag} disabled={!tagLabel.trim()}>
                添加
              </Btn>
              {snap.store.tags.length === 0 && (
                <Btn size="sm" kind="ghost" onClick={seedTags}>
                  一键创建默认标签
                </Btn>
              )}
            </div>
          </div>
        </div>
      </div>

      <SectionTitle>受控配置与备份回滚</SectionTitle>
      <div className="card">
        <div className="set-row">
          <div>
            <div className="t">受控文件（仅改 BEGIN/END 区块与独立片段，不破坏原有配置）</div>
            <div className="d mono" style={{ fontSize: 11.5 }}>
              {snap.gitconfig_path}
            </div>
            <div className="d mono" style={{ fontSize: 11.5 }}>
              {joinPath(snap.home, ".gitconfig.d", "*.gitconfig")}
            </div>
            <div className="d mono" style={{ fontSize: 11.5 }}>
              {joinPath(snap.ssh_gam_dir, "*.sshconfig")}（通过 core.sshCommand 按身份加载）
            </div>
          </div>
          <div className="ctl">
            <Btn size="sm" onClick={onOpenApply}>
              预览 diff
            </Btn>
            <Btn
              size="sm"
              kind={snap.pending_count > 0 ? "accent" : "default"}
              onClick={onOpenApply}
              disabled={snap.pending_count === 0}
            >
              {snap.pending_count > 0 ? `应用 ${snap.pending_count} 个文件` : "已是最新"}
            </Btn>
          </div>
        </div>

        <div className="set-row" style={{ alignItems: "flex-start" }}>
          <div>
            <div className="t">自动备份历史（最多保留 20 份）</div>
            <div className="d">每次写盘前自动备份，点击即可把磁盘配置一键回滚到该时间点</div>
          </div>
          <div className="ctl" style={{ maxWidth: 420, justifyContent: "flex-end" }}>
            {backups.slice(0, 6).map((b) => (
              <Btn
                key={b}
                size="sm"
                disabled={rollingBack !== null}
                onClick={() => doRollback(b)}
              >
                {rollingBack === b ? <span className="spin" /> : `↩ ${formatBackupTime(b)}`}
              </Btn>
            ))}
            {backups.length === 0 && (
              <span className="faint" style={{ fontSize: 12 }}>
                暂无备份
              </span>
            )}
          </div>
        </div>
      </div>

      <SectionTitle>数据迁移</SectionTitle>
      <div className="card">
        <div className="set-row">
          <div>
            <div className="t">导出 / 导入 JSON</div>
            <div className="d">只包含身份、规则、标签与用户名，绝不含私钥内容或{credStoreShort(snap.platform)}密码</div>
          </div>
          <div className="ctl">
            <Btn
              size="sm"
              onClick={async () => {
                setJson(await api.storeJson());
                setJsonMode("export");
              }}
            >
              导出 JSON
            </Btn>
            <Btn
              size="sm"
              onClick={() => {
                setJson("");
                setJsonMode("import");
              }}
            >
              导入 JSON
            </Btn>
          </div>
        </div>
      </div>

      <div className="muted mono" style={{ fontSize: 11, marginTop: 18, lineHeight: 1.8 }}>
        {snap.git_version} · 凭据助手 {snap.credential_helper ?? "未配置"} · 数据目录 {snap.data_dir}
      </div>

      {jsonMode && (
        <Modal
          title={jsonMode === "export" ? "导出配置 JSON" : "导入配置 JSON"}
          width={680}
          onClose={() => setJsonMode(null)}
          footer={
            jsonMode === "export" ? (
              <>
                <Btn onClick={() => setJsonMode(null)}>关闭</Btn>
                <Btn kind="primary" onClick={() => copyText(json, toast, "已复制配置 JSON")}>
                  复制全部
                </Btn>
              </>
            ) : (
              <>
                <Btn onClick={() => setJsonMode(null)}>取消</Btn>
                <Btn
                  kind="primary"
                  onClick={async () => {
                    if (!json.trim()) {
                      toast("请先粘贴 JSON 内容");
                      return;
                    }
                    try {
                      await api.importJson(json);
                      await refresh();
                      setJsonMode(null);
                      toast("已导入配置 · 点右上角「应用变更」写盘生效");
                      onScan();
                    } catch (e) {
                      toast(errText(e));
                    }
                  }}
                >
                  确认导入并替换
                </Btn>
              </>
            )
          }
        >
          <Field
            label="store.json"
            hint={
              jsonMode === "export"
                ? "可安全备份或迁移到另一台电脑（不含密码与私钥）"
                : "导入会整体替换当前的身份与规则配置"
            }
          >
            <textarea
              className="inp mono"
              style={{ height: 320 }}
              readOnly={jsonMode === "export"}
              value={json}
              onChange={(e) => setJson(e.target.value)}
              placeholder='{ "version": 1, "profiles": [...], "rules": [...] }'
            />
          </Field>
        </Modal>
      )}
    </>
  );
}
