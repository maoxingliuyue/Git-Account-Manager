(() => {
  const REPO_URL = "https://github.com/maoxingliuyue/Git-Account-Manager";
  const RELEASES_URL = `${REPO_URL}/releases`;

  // ---------- 1. 明暗主题切换 ----------
  const THEME_KEY = "gam.web.mode";
  const root = document.documentElement;
  const themeBtn = document.getElementById("theme-toggle");
  const themeIcon = document.getElementById("theme-icon");
  const themeLabel = document.getElementById("theme-label");

  function detectSystemMode() {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }

  function applyMode(mode) {
    const resolved = mode === "dark" || mode === "light" ? mode : detectSystemMode();
    root.dataset.mode = resolved;
    if (themeIcon) themeIcon.textContent = resolved === "dark" ? "☾" : "☀";
    if (themeLabel) themeLabel.textContent = resolved === "dark" ? "深色" : "浅色";
  }

  const savedMode = localStorage.getItem(THEME_KEY);
  applyMode(savedMode || "system");

  themeBtn?.addEventListener("click", () => {
    const next = root.dataset.mode === "dark" ? "light" : "dark";
    localStorage.setItem(THEME_KEY, next);
    applyMode(next);
  });

  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (!localStorage.getItem(THEME_KEY)) applyMode("system");
  });

  // ---------- 2. 平台检测 ----------
  function detectPlatform() {
    const ua = navigator.userAgent.toLowerCase();
    const plat = (navigator.userAgentData?.platform || navigator.platform || "").toLowerCase();
    if (plat.includes("win") || ua.includes("windows")) return "windows";
    if (plat.includes("mac") || ua.includes("macintosh")) return "macos";
    return "other";
  }

  const visitorOS = detectPlatform();
  const osBadge = document.getElementById("pv-os-badge");
  if (osBadge) {
    osBadge.textContent =
      visitorOS === "windows" ? "Windows 10/11 原生适配" : visitorOS === "macos" ? "macOS 13+ 原生适配" : "macOS & Windows";
  }

  if (visitorOS === "windows") {
    document.getElementById("card-win")?.classList.add("recommended");
    const badge = document.getElementById("rec-win");
    if (badge) badge.style.display = "inline-block";
  } else if (visitorOS === "macos") {
    document.getElementById("card-mac-arm")?.classList.add("recommended");
    const badge = document.getElementById("rec-mac");
    if (badge) badge.style.display = "inline-block";
  }

  // ---------- 3. 同步 /api/release（Cloudflare Worker 边缘缓存） ----------
  function fmtBytes(bytes) {
    if (!bytes || bytes <= 0) return "";
    const mb = bytes / (1024 * 1024);
    return `${mb.toFixed(1)} MB`;
  }

  function fmtDate(iso) {
    if (!iso) return "";
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return "";
    return d.toLocaleDateString("zh-CN", { year: "numeric", month: "2-digit", day: "2-digit" });
  }

  async function hydrateRelease() {
    const navVer = document.getElementById("nav-version");
    const starsEl = document.getElementById("gh-stars");
    const heroBtn = document.getElementById("hero-primary-dl");
    const heroLabel = document.getElementById("hero-primary-label");
    const dlTitle = document.getElementById("dl-release-title");
    const dlStatus = document.getElementById("dl-release-status");
    const dlAllLink = document.getElementById("dl-all-link");

    const setLink = (id, asset, fallbackUrl, labelWhenReady) => {
      const el = document.getElementById(id);
      if (!el) return;
      if (asset?.url) {
        el.href = asset.url;
        if (labelWhenReady) el.textContent = labelWhenReady;
      } else {
        el.href = fallbackUrl;
      }
    };

    try {
      const res = await fetch("/api/release");
      if (!res.ok) throw new Error("status " + res.status);
      const data = await res.json();

      if (navVer && data.tag) navVer.textContent = data.tag;
      if (starsEl && typeof data.stars === "number" && data.stars > 0) {
        starsEl.textContent = `★ ${data.stars}`;
      }
      if (dlAllLink && data.releaseUrl) dlAllLink.href = data.releaseUrl;

      const assets = data.assets || {};
      const releaseUrl = data.releaseUrl || RELEASES_URL;

      if (data.hasRelease) {
        if (dlTitle) dlTitle.textContent = `最新版本：${data.tag}`;
        if (dlStatus) {
          const dt = fmtDate(data.publishedAt);
          dlStatus.textContent = dt ? `发布于 ${dt} · 已就绪` : "已就绪，点击直接下载";
        }

        setLink("btn-win-exe", assets.winExe, releaseUrl, assets.winExe ? `下载安装程序 (${fmtBytes(assets.winExe.size)})` : undefined);
        setLink("btn-win-msi", assets.winMsi, releaseUrl, assets.winMsi ? `MSI 安装包 (${fmtBytes(assets.winMsi.size)})` : undefined);
        setLink("btn-mac-arm", assets.macArm, releaseUrl, assets.macArm ? `下载 Apple Silicon (${fmtBytes(assets.macArm.size)})` : undefined);
        setLink("btn-mac-intel", assets.macIntel, releaseUrl, assets.macIntel ? `下载 Intel Mac (${fmtBytes(assets.macIntel.size)})` : undefined);

        document.getElementById("meta-win").textContent = assets.winExe
          ? `${assets.winExe.name} · ${fmtBytes(assets.winExe.size)}`
          : "请前往 GitHub Releases 查看 Windows 安装包";
        document.getElementById("meta-mac-arm").textContent = assets.macArm
          ? `${assets.macArm.name} · ${fmtBytes(assets.macArm.size)}`
          : "请前往 GitHub Releases 查看 Apple Silicon 镜像";
        document.getElementById("meta-mac-intel").textContent = assets.macIntel
          ? `${assets.macIntel.name} · ${fmtBytes(assets.macIntel.size)}`
          : "请前往 GitHub Releases 查看 Intel 镜像";

        if (heroBtn && heroLabel) {
          if (visitorOS === "windows" && assets.winExe) {
            heroBtn.href = assets.winExe.url;
            heroLabel.textContent = `下载 Windows 版 (${data.tag})`;
          } else if (visitorOS === "macos" && assets.macArm) {
            heroBtn.href = assets.macArm.url;
            heroLabel.textContent = `下载 macOS 版 (${data.tag})`;
          } else {
            heroBtn.href = "#download";
            heroLabel.textContent = `立即下载 ${data.tag}`;
          }
        }
      } else {
        if (dlTitle) dlTitle.textContent = `当前版本：${data.tag || "v0.1.0"}`;
        if (dlStatus) dlStatus.textContent = "推送首个 v* 标签触发 GitHub Actions 后，直链将自动点亮";
        document.getElementById("meta-win").textContent = "等待 GitHub Release v0.1.0 发布 (.exe / .msi)";
        document.getElementById("meta-mac-arm").textContent = "等待 GitHub Release v0.1.0 发布 (_aarch64.dmg)";
        document.getElementById("meta-mac-intel").textContent = "等待 GitHub Release v0.1.0 发布 (_x64.dmg)";
        if (heroLabel) {
          heroLabel.textContent =
            visitorOS === "windows" ? "获取 Windows 版" : visitorOS === "macos" ? "获取 macOS 版" : "获取安装包";
        }
      }
    } catch {
      if (dlStatus) dlStatus.textContent = "可直接在 GitHub Releases 页面下载全部版本";
    }
  }

  hydrateRelease();

  // ---------- 4. Hero 交互式桌面预览窗口 ----------
  const pvWindow = document.getElementById("app-window");
  const pvContent = document.getElementById("pv-content");
  const pvTabs = {
    profiles: `
      <div class="win-head">
        <h3>身份与凭据（3）</h3>
        <span class="win-pill">1:N HTTPS + SSH 混合凭据</span>
      </div>
      <div class="pv-grid">
        <div class="pv-card">
          <div class="pv-card-head">
            <div class="pv-avatar" style="background:#d94b27">公</div>
            <div>
              <div class="pv-name">公司主账号 <span class="tag accent">GPG</span></div>
              <div class="pv-email">zhang@company.com</div>
            </div>
          </div>
          <div class="pv-tags">
            <span class="tag info">HTTP · git.company.com:7990</span>
            <span class="tag ok">SSH · id_ed25519_work</span>
          </div>
        </div>
        <div class="pv-card">
          <div class="pv-card-head">
            <div class="pv-avatar" style="background:#0f766e">个</div>
            <div>
              <div class="pv-name">个人开源 <span class="tag ok">默认</span></div>
              <div class="pv-email">me@personal.dev</div>
            </div>
          </div>
          <div class="pv-tags">
            <span class="tag info">HTTPS · github.com (lun)</span>
            <span class="tag info">HTTPS · gitee.com</span>
            <span class="tag ok">SSH · id_ed25519_gh</span>
          </div>
        </div>
      </div>
      <div class="pv-row">
        <div class="pv-row-left">
          <span class="tag ok">系统凭据已隔离</span>
          <span>macOS 钥匙串 &amp; Windows 凭据管理器按 <code>(协议, 主机, 用户名)</code> 独立存储，零明文落盘</span>
        </div>
      </div>
    `,
    rules: `
      <div class="win-head">
        <h3>绑定规则（从上到下，越靠上越优先）</h3>
        <span class="win-pill">写盘自动逆序对齐 Git</span>
      </div>
      <div class="pv-list">
        <div class="pv-row">
          <div class="pv-row-left">
            <span class="tag accent">#1 单仓库</span>
            <span class="pv-code-pill">gitdir/i:D:/work/legacy-oss/</span>
            <span>→ <strong>个人开源</strong></span>
          </div>
          <span class="tag ok">命中 1 仓</span>
        </div>
        <div class="pv-row">
          <div class="pv-row-left">
            <span class="tag">#2 目录</span>
            <span class="pv-code-pill">gitdir/i:D:/work/</span>
            <span>→ <strong>公司主账号</strong></span>
          </div>
          <span class="tag ok">命中 11 仓</span>
        </div>
        <div class="pv-row">
          <div class="pv-row-left">
            <span class="tag info">#3 远程 URL</span>
            <span class="pv-code-pill">hasconfig:remote.*.url:https://github.com/**</span>
            <span>→ <strong>个人开源</strong></span>
          </div>
          <span class="tag ok">命中 6 仓</span>
        </div>
      </div>
    `,
    repos: `
      <div class="win-head">
        <h3>仓库体检（18 个本地仓库）</h3>
        <span class="win-pill">多线程并发 · git --show-origin 取证</span>
      </div>
      <div class="pv-list">
        <div class="pv-row">
          <div class="pv-row-left">
            <span class="mono" style="font-weight:600">work/payment-service</span>
            <span class="tag info">HTTP</span>
            <span style="color:var(--muted)">zhang@company.com</span>
          </div>
          <span class="tag ok">● 一致</span>
        </div>
        <div class="pv-row">
          <div class="pv-row-left">
            <span class="mono" style="font-weight:600">work/legacy-oss</span>
            <span class="tag warn">本地覆盖</span>
            <span style="color:var(--muted)">.git/config 硬写了旧邮箱</span>
          </div>
          <span class="tag accent">一键修正</span>
        </div>
        <div class="pv-row">
          <div class="pv-row-left">
            <span class="mono" style="font-weight:600">personal/git-account-manager</span>
            <span class="tag ok">SSH</span>
            <span style="color:var(--muted)">me@personal.dev</span>
          </div>
          <span class="tag ok">● 一致</span>
        </div>
      </div>
    `,
    diff: `
      <div class="win-head">
        <h3>应用前全文件 Diff 预览</h3>
        <span class="win-pill">fsync 原子写 + 自动备份</span>
      </div>
      <pre class="code-body" style="border-radius:10px;padding:14px;background:var(--code-bg);color:var(--code-fg);font-size:12px"><span class="c-cm">  [alias]</span>
<span class="c-cm">  	co = checkout   # 手写配置逐字节保留</span>
<span class="c-ok">+ # >>> git-account-manager (managed) >>></span>
<span class="c-ok">+ [include]</span>
<span class="c-ok">+ 	path = ~/.gitconfig.d/personal.gitconfig</span>
<span class="c-ok">+ [includeIf "gitdir/i:D:/work/"]</span>
<span class="c-ok">+ 	path = ~/.gitconfig.d/company.gitconfig</span>
<span class="c-ok">+ # <<< git-account-manager (managed) <<<</span></pre>
    `,
  };

  function renderPreviewTab(key) {
    if (pvContent) pvContent.innerHTML = pvTabs[key] || pvTabs.profiles;
  }
  renderPreviewTab("profiles");

  document.getElementById("pv-nav")?.addEventListener("click", (e) => {
    const btn = e.target.closest("button[data-tab]");
    if (!btn) return;
    document.querySelectorAll("#pv-nav button").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    renderPreviewTab(btn.dataset.tab);
  });

  document.getElementById("pv-theme-picker")?.addEventListener("click", (e) => {
    const btn = e.target.closest("button[data-pv-theme]");
    if (!btn || !pvWindow) return;
    document.querySelectorAll("#pv-theme-picker button").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    pvWindow.dataset.previewTheme = btn.dataset.pvTheme;
  });

  // ---------- 5. 交互式路由预演 Playground ----------
  const DEMO_PROFILES = {
    company: {
      label: "公司主账号",
      name: "Zhang Work",
      email: "zhang@company.com",
      cred: 'HTTP · zhang_work @ git.company.com:7990（系统凭据隔离）',
      ssh: 'ssh -F "$HOME/.ssh/gam/company.sshconfig"',
      gpg: "开启 (gpgsign = true)",
    },
    personal: {
      label: "个人开源",
      name: "Lun Personal",
      email: "me@personal.dev",
      cred: 'HTTPS · lun @ github.com（系统凭据隔离）',
      ssh: 'ssh -F "$HOME/.ssh/gam/personal.sshconfig"',
      gpg: "关闭 (gpgsign = false)",
    },
  };

  const DEMO_RULES = [
    { kind: "单仓库", type: "pin", pattern: "D:/work/legacy-oss/", profile: "personal" },
    { kind: "目录", type: "dir", pattern: "D:/work/", profile: "company" },
    { kind: "目录", type: "dir", pattern: "~/personal/", profile: "personal" },
    { kind: "远程 URL", type: "url", pattern: "https://github.com/acme-corp/**", profile: "company" },
  ];

  function normDemoPath(s) {
    let p = s.trim().replace(/\\/g, "/");
    if (!p.endsWith("/")) p += "/";
    return p.toLowerCase();
  }

  function isUrl(s) {
    return s.includes("://") || /^[^/\\]+@[^/\\]+:.+/.test(s);
  }

  function globMatch(pat, text) {
    const escaped = pat.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*\*/g, ".*").replace(/\*/g, "[^/]*");
    return new RegExp(`^${escaped}$`, "i").test(text);
  }

  function runDemo() {
    const input = (document.getElementById("demo-input")?.value || "").trim();
    const rulesEl = document.getElementById("demo-rules");
    const resEl = document.getElementById("demo-result");
    if (!rulesEl || !resEl) return;

    const urlMode = isUrl(input);
    const norm = urlMode ? input : normDemoPath(input);
    let winner = null;

    const rowsHtml = DEMO_RULES.map((r) => {
      let rawHit = false;
      let reason = "";
      if (r.type === "pin") {
        rawHit = !urlMode && norm === normDemoPath(r.pattern);
        reason = urlMode ? "URL 输入跳过目录规则" : rawHit ? "单仓库精确匹配" : "不是该仓库";
      } else if (r.type === "dir") {
        rawHit = !urlMode && norm.startsWith(normDemoPath(r.pattern));
        reason = urlMode ? "URL 输入跳过目录规则" : rawHit ? "目录前缀匹配（大小写不敏感）" : "目录不匹配";
      } else {
        rawHit = urlMode && globMatch(r.pattern, input);
        reason = !urlMode ? "仅在匹配 remote URL 时生效" : rawHit ? "remote URL 通配符匹配" : "remote 不匹配";
      }

      let isWin = false;
      if (rawHit && !winner) {
        winner = r;
        isWin = true;
      } else if (rawHit && winner) {
        reason = `命中，但已被更高优先级规则覆盖（${DEMO_PROFILES[winner.profile].label}）`;
      }

      return `
        <div class="rule-step ${isWin ? "hit" : ""}">
          <span class="m">${isWin ? "✓" : "·"}</span>
          <div>
            <div><span class="tag">${r.kind}</span> <code>${r.pattern}</code></div>
            <div style="font-size:11.5px;color:var(--muted);margin-top:2px">${reason}</div>
          </div>
        </div>
      `;
    }).join("");

    rulesEl.innerHTML = rowsHtml;
    const pKey = winner ? winner.profile : "personal";
    const p = DEMO_PROFILES[pKey];
    const source = winner
      ? `${winner.type === "url" ? "hasconfig:remote.*.url:" : "gitdir/i:"}${winner.pattern}`
      : "[include] 默认兜底身份";

    resEl.innerHTML = `
      <div class="kv-row"><span>命中身份</span><span><strong>${p.label}</strong> ${winner ? "" : "(默认兜底)"}</span></div>
      <div class="kv-row"><span>user.name</span><span>${p.name}</span></div>
      <div class="kv-row"><span>user.email</span><span>${p.email}</span></div>
      <div class="kv-row"><span>HTTPS 凭据</span><span>${p.cred}</span></div>
      <div class="kv-row"><span>sshCommand</span><span>${p.ssh}</span></div>
      <div class="kv-row"><span>GPG 签名</span><span>${p.gpg}</span></div>
      <div class="kv-row"><span>生效来源</span><span>${source}</span></div>
    `;
  }

  runDemo();
  document.getElementById("demo-run")?.addEventListener("click", runDemo);
  document.getElementById("demo-input")?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") runDemo();
  });
  document.getElementById("demo-presets")?.addEventListener("click", (e) => {
    const btn = e.target.closest("button[data-val]");
    if (!btn) return;
    const inp = document.getElementById("demo-input");
    if (inp) inp.value = btn.dataset.val;
    runDemo();
  });

  // ---------- 6. 一键复制命令 ----------
  document.querySelectorAll("button[data-copy]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const text = btn.getAttribute("data-copy") || "";
      try {
        await navigator.clipboard.writeText(text);
        const orig = btn.textContent;
        btn.textContent = "已复制 ✓";
        setTimeout(() => (btn.textContent = orig), 1600);
      } catch {
        btn.textContent = "请手动复制";
      }
    });
  });
})();
