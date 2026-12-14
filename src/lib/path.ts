/** 把绝对路径压缩成 ~ 开头，便于阅读 */
export const prettyPath = (p: string, home?: string): string => {
  if (!home) return p;
  const h = home.replace(/\/+$/, "");
  if (p === h) return "~";
  if (p.startsWith(h + "/")) return "~" + p.slice(h.length);
  return p;
};

/** 把 ~ 路径展开成绝对路径，便于与扫描出的仓库路径精确比对 */
export const expandHomePath = (p: string, home?: string): string => {
  const s = p.trim();
  if (!home) return s;
  const h = home.replace(/\/+$/, "");
  if (s === "~") return h;
  if (s.startsWith("~/")) return h + s.slice(1);
  return s;
};

/** 去掉尾部斜杠用于归一比较 */
export const normPath = (p: string, home?: string): string =>
  expandHomePath(p, home).replace(/\/+$/, "");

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
