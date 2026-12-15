import { useEffect, useMemo, useState } from "react";
import { api, errText } from "../api";
import { Badge, Btn, Empty, Field, Icon, Modal } from "../components/ui";
import { ensureSlash, normPath, pickFolder, prettyPath, toSlash } from "../lib/path";
import { RULE_LABEL } from "../types";
import type { RepoEntry, Rule, RuleKind, Store } from "../types";

const syntaxOf = (r: { kind: RuleKind; pattern: string }, platform: string) =>
  r.kind === "url"
    ? `includeIf "hasconfig:remote.*.url:${r.pattern}"`
    : `includeIf "${platform === "windows" ? "gitdir/i:" : "gitdir:"}${ensureSlash(r.pattern)}"`;

const URL_TEMPLATES = [
  { label: "GitHub (HTTPS)", pattern: "https://github.com/**" },
  { label: "GitHub (SSH)", pattern: "git@github.com:**" },
  { label: "Gitee (HTTPS)", pattern: "https://gitee.com/**" },
  { label: "GitLab (HTTPS)", pattern: "https://gitlab.com/**" },
  { label: "指定组织", pattern: "https://github.com/your-org/**" },
];

/** 检测某条规则是否会被上方更高优先级的启用规则完全遮蔽 */
function shadowedByIndex(rules: Rule[], idx: number, home: string): number | null {
  const cur = rules[idx];
  if (!cur.enabled) return null;
  for (let i = 0; i < idx; i++) {
    const up = rules[i];
    if (!up.enabled) continue;
    if (up.kind === cur.kind && up.pattern.trim() === cur.pattern.trim()) {
      return i + 1;
    }
    if (up.kind === "dir" && (cur.kind === "dir" || cur.kind === "repo_pin")) {
      const upDir = ensureSlash(normPath(up.pattern, home));
      const curDir = ensureSlash(normPath(cur.pattern, home));
      if (curDir.startsWith(upDir)) {
        return i + 1;
      }
    }
  }
  return null;
}

export default function Rules({
  store,
  repos,
  home,
  platform,
  hasconfig,
  refresh,
  toast,
  createTick = 0,
}: {
  store: Store;
  repos: RepoEntry[] | null;
  home: string;
  platform: string;
  hasconfig: boolean;
  refresh: () => void;
  toast: (m: string) => void;
  createTick?: number;
}) {
  const [editing, setEditing] = useState<Rule | "new" | null>(null);

  useEffect(() => {
    if (createTick > 0) setEditing("new");
  }, [createTick]);

  const hitCounts = useMemo(() => {
    const m: Record<string, number> = {};
    (repos ?? []).forEach((r) => {
      if (r.winner_rule_id) m[r.winner_rule_id] = (m[r.winner_rule_id] ?? 0) + 1;
    });
    return m;
  }, [repos]);

  const move = async (id: string, dir: number) => {
    const ids = store.rules.map((r) => r.id);
    const i = ids.indexOf(id);
    const j = i + dir;
    if (j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j], ids[i]];
    try {
      await api.reorderRules(ids);
      refresh();
    } catch (e) {
      toast(errText(e));
    }
  };

  const toggle = async (r: Rule) => {
    try {
      await api.toggleRule(r.id, !r.enabled);
      refresh();
    } catch (e) {
      toast(errText(e));
    }
  };

  const del = async (r: Rule) => {
    try {
      await api.deleteRule(r.id);
      refresh();
      toast("规则已删除 · 别忘了点「应用变更」");
    } catch (e) {
      toast(errText(e));
    }
  };

  return (
    <>
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          marginBottom: 14,
          gap: 10,
        }}
      >
        <div className="muted" style={{ fontSize: 12.5 }}>
          顺序即优先级，<b style={{ color: "var(--fg)" }}>越靠上越优先</b>
          。写入 <span className="mono">~/.gitconfig</span> 时会自动逆序，利用 Git「后者覆盖前者」严格对齐。
        </div>
      </div>

      {store.rules.length === 0 && (
        <div className="card">
          <Empty
            title="还没有任何绑定规则"
            hint="推荐先建目录规则（如 ~/personal/ → 个人身份）或远程地址规则（如 https://github.com/** → 个人身份）。"
            action={
              <Btn kind="primary" onClick={() => setEditing("new")}>
                新建第一条规则
              </Btn>
            }
          />
        </div>
      )}

      {store.rules.map((r, i) => {
        const p = store.profiles.find((x) => x.id === r.profile_id);
        const shadowed = shadowedByIndex(store.rules, i, home);
        const hits = hitCounts[r.id] ?? 0;
        const urlUnsupported = r.kind === "url" && !hasconfig;

        return (
          <div className={`rule ${!r.enabled ? "disabled" : ""}`} key={r.id}>
            <div className="rule-order">
              <button onClick={() => move(r.id, -1)} disabled={i === 0} title="上移提高优先级">
                ▲
              </button>
              <span className="num">{i + 1}</span>
              <button
                onClick={() => move(r.id, 1)}
                disabled={i === store.rules.length - 1}
                title="下移降低优先级"
              >
                ▼
              </button>
            </div>
            <div className="rule-main">
              <div className="rule-line1">
                <Badge cls={r.kind === "repo_pin" ? "prim" : r.kind === "url" ? "info" : ""}>
                  {RULE_LABEL[r.kind]}
                </Badge>
                <span className="rule-syntax">{syntaxOf(r, platform)}</span>
                {repos && <Badge cls={hits > 0 ? "ok" : ""}>命中 {hits} 仓</Badge>}
                {!r.enabled && <Badge cls="warn">已停用</Badge>}
                {shadowed && (
                  <Badge cls="warn">可能被规则 #{shadowed} 遮蔽（建议上移）</Badge>
                )}
                {urlUnsupported && <Badge cls="bad">需 Git ≥ 2.36</Badge>}
              </div>
              <div className="rule-line2">
                当 <span className="mono">{prettyPath(r.pattern, home)}</span> 命中时，使用
                <b>{p?.label ?? "（关联身份已删除）"}</b>
                {p && <span className="mono faint">({p.user_email})</span>}
              </div>
            </div>
            <div className="rule-right">
              <Btn size="sm" kind="ghost" onClick={() => setEditing(r)} title="编辑规则">
                <Icon name="edit" size={13} /> 编辑
              </Btn>
              <Btn size="sm" kind="ghost" onClick={() => del(r)}>
                删除
              </Btn>
              <div
                className={`switch ${r.enabled ? "on" : ""}`}
                onClick={() => toggle(r)}
                role="switch"
                aria-checked={r.enabled}
              />
            </div>
          </div>
        );
      })}

      <div className="muted" style={{ fontSize: 11.5, marginTop: 16, lineHeight: 1.8 }}>
        提示：在远程 URL 模式里，<span className="mono">*</span> 不跨 <span className="mono">/</span>，
        <span className="mono">**</span> 才跨多级路径。例：<span className="mono">https://github.com/**</span>{" "}
        可匹配所有 GitHub HTTPS 仓库；<span className="mono">git@github.com:org/**</span> 可匹配指定组织的 SSH 仓库。
      </div>

      {editing && (
        <RuleForm
          initial={editing === "new" ? null : editing}
          store={store}
          home={home}
          platform={platform}
          onClose={() => setEditing(null)}
          toast={toast}
          refresh={refresh}
        />
      )}
    </>
  );
}

function RuleForm({
  initial,
  store,
  home,
  platform,
  onClose,
  toast,
  refresh,
}: {
  initial: Rule | null;
  store: Store;
  home: string;
  platform: string;
  onClose: () => void;
  toast: (m: string) => void;
  refresh: () => void;
}) {
  const [kind, setKind] = useState<RuleKind>(initial?.kind ?? "dir");
  const [pattern, setPattern] = useState(initial?.pattern ?? "~/personal/");
  const [profileId, setProfileId] = useState(
    initial?.profile_id ?? store.profiles[0]?.id ?? ""
  );

  const save = async () => {
    if (!pattern.trim() || !profileId) {
      toast("请填写匹配条件并选择身份");
      return;
    }
    const cleanPattern =
      kind === "url" ? pattern.trim() : ensureSlash(toSlash(pattern.trim()));
    const rule: Rule = {
      id: initial?.id ?? "",
      profile_id: profileId,
      kind,
      pattern: cleanPattern,
      enabled: initial?.enabled ?? true,
    };
    try {
      await api.saveRule(rule);
      refresh();
      onClose();
      toast(initial ? "规则已更新 · 点「应用变更」写盘" : "规则已添加（置顶）· 点「应用变更」写盘");
    } catch (e) {
      toast(errText(e));
    }
  };

  return (
    <Modal
      title={initial ? "编辑绑定规则" : "新建绑定规则"}
      width={580}
      onClose={onClose}
      footer={
        <>
          <Btn onClick={onClose}>取消</Btn>
          <Btn kind="primary" onClick={save}>
            {initial ? "保存修改" : "添加规则"}
          </Btn>
        </>
      }
    >
      <div className="form">
        <Field label="匹配方式">
          <select
            className="inp"
            value={kind}
            onChange={(e) => {
              const k = e.target.value as RuleKind;
              setKind(k);
              if (!initial) {
                setPattern(k === "url" ? "https://github.com/**" : "~/personal/");
              }
            }}
          >
            <option value="dir">按目录前缀（最稳妥，新建/克隆即生效）</option>
            <option value="url">按远程 URL 模式（哪怕目录放混也能识别）</option>
            <option value="repo_pin">按单个仓库路径（精确覆盖）</option>
          </select>
        </Field>

        <Field
          label={kind === "url" ? "remote URL 模式" : "目录 / 仓库路径"}
          hint={
            kind === "url"
              ? "支持 *（单段）和 **（跨斜杠）。需要 Git ≥ 2.36"
              : kind === "repo_pin"
                ? "精确匹配这一个仓库"
                : "覆盖该目录下的所有仓库（自动补全尾斜杠）"
          }
        >
          <div style={{ display: "flex", gap: 6 }}>
            <input
              className="inp mono"
              value={pattern}
              onChange={(e) => setPattern(e.target.value)}
            />
            {kind !== "url" && (
              <Btn
                className="field-btn"
                onClick={async () => {
                  const dir = await pickFolder(
                    kind === "repo_pin" ? "选择仓库文件夹" : "选择目录"
                  );
                  if (dir) setPattern(ensureSlash(prettyPath(dir, home)));
                }}
              >
                选择目录…
              </Btn>
            )}
          </div>
        </Field>

        {kind === "url" && (
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
            <span className="faint" style={{ fontSize: 11 }}>
              常用模板：
            </span>
            {URL_TEMPLATES.map((t) => (
              <Btn key={t.label} size="sm" onClick={() => setPattern(t.pattern)}>
                {t.label}
              </Btn>
            ))}
          </div>
        )}

        <Field label="命中后使用身份">
          <select
            className="inp"
            value={profileId}
            onChange={(e) => setProfileId(e.target.value)}
          >
            {store.profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label} · {p.user_email}
              </option>
            ))}
          </select>
        </Field>

        <div>
          <div style={{ fontSize: 11.5, fontWeight: 600, color: "var(--muted)", marginBottom: 5 }}>
            生成的 Git 配置
          </div>
          <div className="code">
            {syntaxOf({ kind, pattern }, platform)}
            {"\n\tpath = ~/.gitconfig.d/" + (profileId || "<profile>") + ".gitconfig"}
          </div>
        </div>
      </div>
    </Modal>
  );
}
