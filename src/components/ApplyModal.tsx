import { useEffect, useState } from "react";
import { api, errText } from "../api";
import { Btn, Modal } from "./ui";
import type { ApplyPlan } from "../types";

/** 轻量行级 diff；超过阈值时退化为前后对照，避免超大配置文件卡死界面 */
function computeDiff(before: string, after: string): { t: " " | "+" | "-"; s: string }[] {
  const norm = (s: string) => s.replace(/\r\n/g, "\n");
  const a = before ? norm(before).split("\n") : [];
  const b = after ? norm(after).split("\n") : [];
  if (a.length * b.length > 250_000) {
    return [
      ...a.map((s) => ({ t: "-" as const, s })),
      ...b.map((s) => ({ t: "+" as const, s })),
    ];
  }
  const m = a.length;
  const n = b.length;
  const dp: Int32Array[] = Array.from({ length: m + 1 }, () => new Int32Array(n + 1));
  for (let i = m - 1; i >= 0; i--) {
    for (let j = n - 1; j >= 0; j--) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const out: { t: " " | "+" | "-"; s: string }[] = [];
  let i = 0;
  let j = 0;
  while (i < m && j < n) {
    if (a[i] === b[j]) {
      out.push({ t: " ", s: a[i] });
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      out.push({ t: "-", s: a[i] });
      i++;
    } else {
      out.push({ t: "+", s: b[j] });
      j++;
    }
  }
  while (i < m) out.push({ t: "-", s: a[i++] });
  while (j < n) out.push({ t: "+", s: b[j++] });
  return out;
}

export default function ApplyModal({
  onClose,
  onApplied,
  toast,
}: {
  onClose: () => void;
  onApplied: () => void;
  toast: (m: string) => void;
}) {
  const [plan, setPlan] = useState<ApplyPlan | null>(null);
  const [tab, setTab] = useState(0);
  const [applying, setApplying] = useState(false);

  useEffect(() => {
    api
      .preview()
      .then((p) => {
        setPlan(p);
        setTab(0);
      })
      .catch((e) => toast("加载变更预览失败：" + errText(e)));
  }, [toast]);

  const apply = async () => {
    setApplying(true);
    try {
      const res = await api.applyConfig();
      toast(`已应用并备份 · 写入 ${res.changes.length} 个文件`);
      onApplied();
      onClose();
    } catch (e) {
      toast("应用失败：" + errText(e));
    } finally {
      setApplying(false);
    }
  };

  const changes = plan?.changes ?? [];
  const cur = changes[tab];

  return (
    <Modal
      title={changes.length ? `应用配置 · ${changes.length} 个文件将变更` : "配置已是最新"}
      width={760}
      onClose={onClose}
      footer={
        <>
          <Btn onClick={onClose}>关闭</Btn>
          <Btn
            kind="accent"
            onClick={apply}
            disabled={!plan || applying || changes.length === 0}
          >
            {applying ? <span className="spin" /> : "确认应用并自动备份"}
          </Btn>
        </>
      }
    >
      {!plan && (
        <div style={{ display: "flex", gap: 8, alignItems: "center", padding: 20, color: "var(--muted)" }}>
          <span className="spin" /> 正在计算配置差异…
        </div>
      )}

      {plan && plan.conflicts.length > 0 && (
        <div className="verdict bad" style={{ marginBottom: 12 }}>
          <div>
            <b>检测到受控区块外的潜在冲突：</b>
            {plan.conflicts.map((c, i) => (
              <div key={i} style={{ marginTop: 3 }}>
                • {c}
              </div>
            ))}
          </div>
        </div>
      )}

      {plan && changes.length === 0 && (
        <div className="muted" style={{ fontSize: 13, padding: "12px 0" }}>
          磁盘上的 Git 与 SSH 配置已与 App 当前状态完全一致，无需写入。
        </div>
      )}

      {plan && changes.length > 0 && (
        <>
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginBottom: 10 }}>
            {changes.map((c, i) => (
              <Btn
                key={c.path}
                size="sm"
                kind={i === tab ? "primary" : "default"}
                onClick={() => setTab(i)}
              >
                {c.label}
                {c.removed ? " (删除)" : !c.existed ? " (新建)" : ""}
              </Btn>
            ))}
          </div>
          {cur && (
            <>
              <div className="mono faint" style={{ fontSize: 11, marginBottom: 6 }}>
                {cur.path}
              </div>
              <div className="code">
                {computeDiff(cur.before, cur.after).map((l, i) => (
                  <span key={i} className={l.t === "+" ? "add" : l.t === "-" ? "del" : ""}>
                    {(l.t === " " ? "  " : l.t + " ") + l.s}
                    {l.t === " " ? "\n" : ""}
                  </span>
                ))}
              </div>
            </>
          )}
        </>
      )}
    </Modal>
  );
}
