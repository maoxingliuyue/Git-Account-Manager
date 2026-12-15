import { api } from "../api";

export type ThemeId = "ember" | "glass" | "cobalt" | "pine" | "violet" | "amber";
export type AppearanceMode = "system" | "light" | "dark";

export interface ThemeMeta {
  id: ThemeId;
  name: string;
  desc: string;
  lightSwatches: [string, string, string]; // [bg, side, accent]
  darkSwatches: [string, string, string];
  isGlass?: boolean;
}

export const THEMES: ThemeMeta[] = [
  {
    id: "glass",
    name: "液态玻璃",
    desc: "通透流动光晕 + 折射磨砂高光",
    lightSwatches: ["#e9f2ff", "#eef0ff", "#0284c7"],
    darkSwatches: ["#0a1020", "#131c33", "#38bdf8"],
    isGlass: true,
  },
  {
    id: "ember",
    name: "暖瓷陶红",
    desc: "暖瓷白 / 曜石黑 + Git 陶红",
    lightSwatches: ["#f6f6f3", "#efefe9", "#d94b27"],
    darkSwatches: ["#111113", "#18181b", "#f06543"],
  },
  {
    id: "cobalt",
    name: "冷雾钴蓝",
    desc: "瑞士冷灰 / 深海板岩 + 钴蓝",
    lightSwatches: ["#f4f6fa", "#e9eef6", "#2563eb"],
    darkSwatches: ["#0d1117", "#161b22", "#3b82f6"],
  },
  {
    id: "pine",
    name: "松烟墨绿",
    desc: "竹纸浅灰 / 墨松深灰 + 松绿",
    lightSwatches: ["#f4f7f5", "#e9efeb", "#0f766e"],
    darkSwatches: ["#0f1412", "#161d1a", "#14b8a6"],
  },
  {
    id: "violet",
    name: "暮光紫韵",
    desc: "柔雾云白 / 午夜紫灰 + 靛紫",
    lightSwatches: ["#f7f5fa", "#eeebf5", "#6d28d9"],
    darkSwatches: ["#111018", "#181623", "#8b5cf6"],
  },
  {
    id: "amber",
    name: "琥珀羊皮",
    desc: "温润米纸 / 浓缩深棕 + 暖琥珀",
    lightSwatches: ["#f8f5ee", "#efe9dc", "#c26b12"],
    darkSwatches: ["#15120e", "#1e1914", "#e59235"],
  },
];

const THEME_KEY = "gam.theme";
const APPEARANCE_KEY = "gam.appearance";

export function loadTheme(): ThemeId {
  const raw = localStorage.getItem(THEME_KEY);
  if (raw && THEMES.some((t) => t.id === raw)) return raw as ThemeId;
  return "glass";
}

export function loadAppearance(): AppearanceMode {
  const raw = localStorage.getItem(APPEARANCE_KEY);
  if (raw === "light" || raw === "dark" || raw === "system") return raw;
  return "system";
}

export function resolveMode(mode: AppearanceMode): "light" | "dark" {
  if (mode === "light" || mode === "dark") return mode;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

let switchTimer: number | undefined;

export function applyTheme(theme: ThemeId, appearance: AppearanceMode, animate = true) {
  localStorage.setItem(THEME_KEY, theme);
  localStorage.setItem(APPEARANCE_KEY, appearance);
  const el = document.documentElement;
  if (animate) {
    el.classList.add("theme-switching");
    window.clearTimeout(switchTimer);
    switchTimer = window.setTimeout(() => el.classList.remove("theme-switching"), 420);
  }
  el.dataset.theme = theme;
  el.dataset.mode = resolveMode(appearance);
  // 同步原生窗口标题栏明暗色（Windows DWM 深色标题栏 & macOS）
  api.setWindowTheme(appearance).catch(() => {});
}

export function initTheme() {
  const theme = loadTheme();
  const appearance = loadAppearance();
  applyTheme(theme, appearance, false);

  const mq = window.matchMedia("(prefers-color-scheme: dark)");
  mq.addEventListener("change", () => {
    if (loadAppearance() === "system") {
      applyTheme(loadTheme(), "system", true);
    }
  });
}
