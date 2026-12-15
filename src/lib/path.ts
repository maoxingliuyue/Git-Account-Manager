/** 统一把反斜杠转为正斜杠 */
export const toSlash = (p: string): string => p.replace(/\\/g, "/");

/** 判断是否是 Windows 风格绝对路径（如 C:\...、C:/...、\\server\share） */
export const isWindowsPath = (p?: string): boolean =>
  !!p && (/^[a-zA-Z]:[\\/]/.test(p) || p.startsWith("\\\\"));

/** 去掉尾部斜杠（保留根目录 "/" 和 Windows 盘符根 "C:/"） */
const stripTrailingSlash = (s: string): string => {
  const trimmed = s.replace(/\/+$/, "");
  if (trimmed === "" && s.startsWith("/")) return "/";
  if (/^[a-zA-Z]:$/.test(trimmed)) return trimmed + "/";
  return trimmed;
};

/** 补全单个尾部正斜杠（供 gitdir: / gitdir/i: 使用） */
export const ensureSlash = (p: string): string => {
  const s = toSlash(p.trim()).replace(/\/+$/, "");
  return s ? s + "/" : "/";
};

/** 把绝对路径压缩成 ~ 开头，便于阅读（兼容 macOS 与 Windows 反斜杠 / 大小写） */
export const prettyPath = (p: string, home?: string): string => {
  if (!home) return p;
  const pSlash = toSlash(p);
  const hSlash = stripTrailingSlash(toSlash(home));
  if (!hSlash) return p;
  const win = isWindowsPath(home) || isWindowsPath(p);
  const pCmp = win ? pSlash.toLowerCase() : pSlash;
  const hCmp = win ? hSlash.toLowerCase() : hSlash;
  if (pCmp === hCmp) return "~";
  if (pCmp.startsWith(hCmp + "/")) return "~" + pSlash.slice(hSlash.length);
  return p;
};

/** 把 ~ 路径展开成绝对路径，便于与扫描出的仓库路径精确比对 */
export const expandHomePath = (p: string, home?: string): string => {
  const s = toSlash(p.trim());
  if (!home) return s;
  const h = stripTrailingSlash(toSlash(home));
  if (s === "~") return h;
  if (s.startsWith("~/")) return h + s.slice(1);
  return s;
};

/** 归一路径用于相等与前缀比较（统一正斜杠、去尾斜杠；Windows 路径小写归一） */
export const normPath = (p: string, home?: string): string => {
  const expanded = stripTrailingSlash(expandHomePath(p, home));
  const win = isWindowsPath(expanded) || isWindowsPath(home);
  return win ? expanded.toLowerCase() : expanded;
};

/** 取路径末尾若干段用于紧凑展示（兼容 / 与 \） */
export const pathTail = (p: string, count = 2): string => {
  const segs = p.split(/[\\/]+/).filter(Boolean);
  if (segs.length === 0) return p;
  return segs.slice(-count).join("/");
};

/** 拼接展示路径，按首段风格选择分隔符 */
export const joinPath = (base: string, ...rest: string[]): string => {
  const sep = base.includes("\\") ? "\\" : "/";
  const cleanBase = base.replace(/[\\/]+$/, "");
  const cleanRest = rest.map((r) => r.replace(/^[\\/]+|[\\/]+$/g, "")).filter(Boolean);
  return [cleanBase, ...cleanRest].join(sep);
};

/** 从 store.repo_tags 安全读取某仓库标签（兼容正反斜杠与 Windows 大小写） */
export const lookupRepoTag = (
  repoTags: Record<string, string>,
  repoPath: string,
  home?: string
): string | undefined => {
  const exactKey = stripTrailingSlash(toSlash(repoPath.trim()));
  if (repoTags[exactKey]) return repoTags[exactKey];
  const target = normPath(repoPath, home);
  for (const [k, v] of Object.entries(repoTags)) {
    if (normPath(k, home) === target) return v;
  }
  return undefined;
};

/** 平台对应的系统凭据库名称（长/短） */
export const credStoreName = (platform?: string): string =>
  platform === "windows"
    ? "Windows 凭据管理器"
    : platform === "macos"
      ? "macOS 钥匙串"
      : "系统凭据存储";

export const credStoreShort = (platform?: string): string =>
  platform === "windows"
    ? "Windows 凭据管理器"
    : platform === "macos"
      ? "系统钥匙串"
      : "系统凭据存储";

/** 打开系统文件夹选择器；取消返回 null */
export const pickFolder = async (title = "选择文件夹"): Promise<string | null> => {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, multiple: false, title });
  return typeof picked === "string" ? picked : null;
};

/** 打开系统文件选择器（用于选择自定义 SSH 私钥路径） */
export const pickFile = async (title = "选择文件"): Promise<string | null> => {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: false, multiple: false, title });
  return typeof picked === "string" ? picked : null;
};
