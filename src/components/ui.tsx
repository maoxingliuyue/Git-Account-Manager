import React from "react";

export const Icon = ({ name, size = 15 }: { name: string; size?: number }) => {
  const p: Record<string, React.ReactNode> = {
    dash: (
      <>
        <rect x="3.5" y="3.5" width="7" height="7" rx="1.8" />
        <rect x="13.5" y="3.5" width="7" height="7" rx="1.8" />
        <rect x="3.5" y="13.5" width="7" height="7" rx="1.8" />
        <rect x="13.5" y="13.5" width="7" height="7" rx="1.8" />
      </>
    ),
    user: (
      <>
        <circle cx="12" cy="8.2" r="3.4" />
        <path d="M5 20.2c1.2-3.4 3.8-5.1 7-5.1s5.8 1.7 7 5.1" />
      </>
    ),
    rules: (
      <>
        <path d="M4 7h9M17 7h3M4 17h4M12 17h8" />
        <circle cx="15" cy="7" r="2.2" />
        <circle cx="10" cy="17" r="2.2" />
      </>
    ),
    repo: (
      <>
        <path d="M5.5 4.5A1.5 1.5 0 0 1 7 3h11a1 1 0 0 1 1 1v14.5" />
        <path d="M5.5 4.5v15A1.5 1.5 0 0 0 7 21h12" />
        <path d="M9.5 3v6.5L11.7 8 14 9.5V3" />
      </>
    ),
    play: (
      <>
        <circle cx="11" cy="11" r="6.5" />
        <path d="m16 16 4 4" />
      </>
    ),
    set: (
      <>
        <circle cx="12" cy="12" r="3" />
        <path d="M12 3v2.2M12 18.8V21M21 12h-2.2M5.2 12H3M18.4 5.6l-1.6 1.6M7.2 16.8l-1.6 1.6M18.4 18.4l-1.6-1.6M7.2 7.2 5.6 5.6" />
      </>
    ),
    plus: <path d="M12 5v14M5 12h14" />,
    scan: (
      <>
        <path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2" />
        <path d="M8 12h8" />
      </>
    ),
    key: (
      <>
        <circle cx="8" cy="15" r="3.5" />
        <path d="m10.7 12.3 8.8-8.8M16.5 6.5l2 2M14 9l2 2" />
      </>
    ),
    lock: (
      <>
        <rect x="5" y="11" width="14" height="9.5" rx="2" />
        <path d="M8 11V7.8a4 4 0 0 1 8 0V11" />
      </>
    ),
    copy: (
      <>
        <rect x="9" y="9" width="11" height="11" rx="2" />
        <path d="M5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1" />
      </>
    ),
    check: <path d="m5 12.5 4.5 4.5L19 7.5" />,
    warn: (
      <>
        <path d="M12 3.5 21 19.5H3L12 3.5Z" />
        <path d="M12 9.5v4.5M12 16.8h.01" />
      </>
    ),
    search: (
      <>
        <circle cx="11" cy="11" r="6.5" />
        <path d="m16 16 4 4" />
      </>
    ),
    pin: (
      <>
        <path d="M12 17v4M8 4h8l-1.2 5.5 2.7 2.5v1.5H6.5V12l2.7-2.5L8 4Z" />
      </>
    ),
    edit: (
      <>
        <path d="M4 20h4l10.5-10.5a2 2 0 0 0-4-4L4 16v4Z" />
      </>
    ),
    apply: (
      <>
        <path d="M12 3v12m0 0-4-4m4 4 4-4" />
        <path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2" />
      </>
    ),
    help: (
      <>
        <circle cx="12" cy="12" r="9" />
        <path d="M9.6 9.3a2.5 2.5 0 0 1 4.7 1.1c0 1.6-2.3 2.1-2.3 3.4" />
        <path d="M12 17.2h.01" />
      </>
    ),
    palette: (
      <>
        <circle cx="12" cy="12" r="9" />
        <circle cx="9.2" cy="9.5" r="1.1" fill="currentColor" stroke="none" />
        <circle cx="14.5" cy="9.2" r="1.1" fill="currentColor" stroke="none" />
        <circle cx="8.5" cy="14" r="1.1" fill="currentColor" stroke="none" />
        <circle cx="15" cy="14.5" r="1.4" fill="currentColor" stroke="none" />
      </>
    ),
  };
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.65"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      {p[name]}
    </svg>
  );
};

/** 品牌图标：曜石黑底盘 + Git 分叉身份路由节点（与新版 App 图标统一） */
export const LogoMark = ({ size = 32 }: { size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden>
    <defs>
      <linearGradient id="gam-bg" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stopColor="#26262c" />
        <stop offset="1" stopColor="#121215" />
      </linearGradient>
      <linearGradient id="gam-ember" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stopColor="#ff7b52" />
        <stop offset="1" stopColor="#d94420" />
      </linearGradient>
    </defs>
    <rect x="2" y="2" width="60" height="60" rx="15" fill="url(#gam-bg)" />
    <rect x="2.75" y="2.75" width="58.5" height="58.5" rx="14.25" fill="none" stroke="#ffffff" strokeOpacity="0.12" strokeWidth="1.5" />
    {/* 主干：起点到底部汇总 */}
    <path d="M22 19v26" stroke="#f4f4f0" strokeWidth="4.2" strokeLinecap="round" opacity="0.92" />
    {/* 分支路由曲线：指向右侧高亮身份节点 */}
    <path d="M22 39c0-9 20-7 20-18" fill="none" stroke="url(#gam-ember)" strokeWidth="4.2" strokeLinecap="round" />
    {/* 左上默认节点 */}
    <circle cx="22" cy="19" r="5.5" fill="#18181c" stroke="#f4f4f0" strokeWidth="3.5" />
    {/* 左下汇聚基点 */}
    <circle cx="22" cy="45" r="5.5" fill="#f4f4f0" />
    {/* 右上激活身份节点（陶红） */}
    <circle cx="42" cy="21" r="6.8" fill="url(#gam-ember)" />
    <circle cx="42" cy="21" r="2.4" fill="#fff7f4" />
  </svg>
);

export const Btn = ({
  children,
  kind = "default",
  size,
  onClick,
  disabled,
  title,
  className,
}: {
  children: React.ReactNode;
  kind?: "default" | "primary" | "accent" | "ghost" | "danger";
  size?: "sm";
  onClick?: () => void;
  disabled?: boolean;
  title?: string;
  className?: string;
}) => (
  <button
    className={`btn ${kind === "default" ? "" : kind} ${size === "sm" ? "sm" : ""} ${className ?? ""}`}
    onClick={onClick}
    disabled={disabled}
    title={title}
  >
    {children}
  </button>
);

export const Badge = ({ children, cls = "" }: { children: React.ReactNode; cls?: string }) => (
  <span className={`badge ${cls}`}>{children}</span>
);

export const Avatar = ({
  color,
  initial,
  size,
}: {
  color: string;
  initial: string;
  size?: "sm" | "lg";
}) => (
  <div className={`avatar ${size ?? ""}`} style={{ background: color }}>
    {initial}
  </div>
);

export const StatusDot = ({ cls, text }: { cls: string; text: string }) => (
  <span className={`status ${cls}`}>
    <span className="dot" />
    {text}
  </span>
);

export const Switch = ({ on, onChange }: { on: boolean; onChange: (v: boolean) => void }) => (
  <div
    className={`switch ${on ? "on" : ""}`}
    onClick={() => onChange(!on)}
    role="switch"
    aria-checked={on}
  />
);

export const SectionTitle = ({
  children,
  right,
}: {
  children: React.ReactNode;
  right?: React.ReactNode;
}) => (
  <div className="section-title">
    <span>{children}</span>
    {right}
  </div>
);

export const Empty = ({
  title,
  hint,
  action,
}: {
  title: string;
  hint?: string;
  action?: React.ReactNode;
}) => (
  <div className="empty">
    <b>{title}</b>
    {hint && <div>{hint}</div>}
    {action && <div style={{ marginTop: 14 }}>{action}</div>}
  </div>
);

let layerSeq = 40;
export const nextLayer = () => (layerSeq += 2);

export const Modal = ({
  title,
  children,
  footer,
  onClose,
  width,
}: {
  title: string;
  children: React.ReactNode;
  footer?: React.ReactNode;
  onClose: () => void;
  width?: number;
}) => {
  const [z] = React.useState(() => nextLayer());
  return (
    <>
      <div className="overlay" style={{ zIndex: z }} onClick={onClose} />
      <div
        className="modal"
        style={{ zIndex: z + 1, width: width ? `min(${width}px, 94vw)` : undefined }}
      >
        <div className="modal-head">
          <h3>{title}</h3>
          <Btn kind="ghost" size="sm" onClick={onClose}>
            ✕
          </Btn>
        </div>
        <div className="modal-body">{children}</div>
        {footer && <div className="modal-foot">{footer}</div>}
      </div>
    </>
  );
};

export const Field = ({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: React.ReactNode;
}) => (
  <div className="field">
    <label>{label}</label>
    {children}
    {hint && <span className="hint">{hint}</span>}
  </div>
);

export const initialOf = (label: string) => (label.trim()[0] ?? "?").toUpperCase();

export const copyText = async (text: string, toast: (m: string) => void, okMsg = "已复制") => {
  try {
    await navigator.clipboard.writeText(text);
    toast(okMsg);
  } catch {
    toast("复制失败");
  }
};
