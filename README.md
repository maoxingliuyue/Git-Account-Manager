<p align="center">
  <img src="assets/icon.png" width="112" height="112" alt="Git Account Manager Icon" />
</p>

<h1 align="center">Git Account Manager · Git 账号管理器</h1>

<p align="center">
  <a href="https://git.wuliapi.top"><img src="https://img.shields.io/badge/Website-git.wuliapi.top-d94b27?style=flat-square" alt="Website" /></a>
  <a href="https://github.com/maoxingliuyue/Git-Account-Manager/releases"><img src="https://img.shields.io/github/v/release/maoxingliuyue/Git-Account-Manager?style=flat-square&color=0284c7" alt="Release" /></a>
  <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Windows-15803d?style=flat-square" alt="Platform" />
  <a href="./LICENSE"><img src="https://img.shields.io/badge/License-MIT-3f3f46?style=flat-square" alt="MIT License" /></a>
</p>

<p align="center">
  一款基于 <b>Tauri 2 + Rust + React</b> 的跨平台桌面工具（支持 <b>macOS / Windows</b>），用于统一管理多平台 Git 身份与凭据（GitHub / GitLab / Gitee / Bitbucket / 自建仓库）。<br/>
  按<b>目录、远程 URL、单仓库</b>自动切换 <code>user.name</code>、<code>user.email</code>、<b>HTTPS 账号密码（系统凭据隔离）</b>与 <b>SSH Key</b>。
</p>

<p align="center">
  <b>核心理念：</b>不拦截 git 命令、不依赖后台常驻进程 —— 编排 Git 原生配置，关掉 App 一样永久生效。<br/>
  🌐 官网与安装包下载：<a href="https://git.wuliapi.top">https://git.wuliapi.top</a>
</p>

---

## 为什么做这个工具？

一台开发机同时跑公司项目（如内网 Bitbucket / GitLab，HTTP/HTTPS 账号密码）和个人项目（GitHub / Gitee / GitLab，HTTPS Token 或 SSH Key）时，很容易遇到：

- **署名串味**：在公司仓库提交出个人邮箱，或在开源项目里暴露公司邮箱；
- **HTTPS 凭据打架**：系统凭据库默认只按域名查密码，同平台多账号互相覆盖，被迫反复重新登录；
- **SSH Key 错配**：多把私钥混在 `~/.ssh/config`，`git push` 报 `Permission denied (publickey)`；
- **配置黑盒**：某个仓库到底用了谁的邮箱、是不是被 `.git/config` 本地硬覆盖了，排查很费劲。

**Git Account Manager** 把这些全部可视化、自动化，并用真实 `git` 对照测试兜底正确性。

---

## 核心特性

### 1. 多身份 + 1:N 混合凭据（HTTPS & SSH 共存）
- 一个**身份（Profile）**可同时绑定多条平台凭据，支持 **GitHub / GitLab / Gitee / Bitbucket / 自定义主机**，支持自定义端口。
- **HTTPS / HTTP 账号密码隔离**：生成 `[credential "<协议>://<主机>"] username = ...`，在 macOS 配合 `osxkeychain`、在 Windows 配合 Git Credential Manager (`manager` / Windows 凭据管理器) 按 **`(协议, 主机, 用户名)`** 三元组隔离保存密码或 Personal Access Token；App 内可直接离线检查、写入或清除凭据，**绝不在任何配置文件或 JSON 中保存明文密码**。
- **SSH Key 彻底隔离**：为每个含 SSH 凭据的身份生成独立配置 `~/.ssh/gam/<profile_id>.sshconfig`，通过单值配置 `core.sshCommand` 加载，并用 `Match !host ... Include ~/.ssh/config` 防止原有 `~/.ssh/config` 里的密钥串味，同时支持嵌套规则覆盖、自定义端口、`ssh://` 协议、直连测试、一键生成 ED25519 密钥与权限检查修复（macOS 600 / Windows NTFS ACL）。
- 支持按身份独立开关 GPG 提交签名（显式输出 `gpgsign = true/false`，避免嵌套规则泄漏）。

### 2. 三类绑定规则，优先级所见即所得
- **目录规则**（macOS/Linux `includeIf "gitdir:..."`；Windows 大小写不敏感 `includeIf "gitdir/i:..."`）：按项目目录批量覆盖，新建或克隆即生效，自动处理软链接路径（如 macOS `/var` → `/private/var`、Windows 8.3 短路径与反斜杠规范化）。
- **远程 URL 规则**（`includeIf "hasconfig:remote.*.url:..."`，需 Git ≥ 2.36）：即使目录放混，也能按 `https://github.com/**`、`git@gitee.com:**` 等远程地址自动识别。
- **单仓库绑定**：置顶覆盖单个例外仓库。
- 列表**越靠上优先级越高**，写盘时自动逆序写入，严格对齐 Git「后者覆盖前者」语义；内置规则遮蔽检测与命中仓库数统计。

### 3. 仓库体检与一键修正闭环
- 多线程并发扫描指定根目录下的 Git 仓库，调用真实 `git config --show-scope --show-origin` 取证。
- 清晰区分五种状态：**一致 / 不匹配 / 未绑定 / 未认领 / 无远程**，并额外识别：
  - **本地覆盖**：检出仓库自身 `.git/config` 硬写的 `user.*`（优先级高于全局规则），支持一键清除本地覆盖；
  - **协议不匹配**：检出「仓库是 HTTPS 但身份只配了 SSH（或反之）」的隐蔽坑。
- 支持按身份分组、状态筛选、关键词搜索、分类标签筛选（标签纯分类，不参与身份解析）与**一键批量修正**。

### 4. 预演（Dry-run）
- 输入任意路径、选择本地仓库或粘贴 remote URL，实时展示每条规则的命中/覆盖过程、最终生效的署名与凭据、以及完整来源链；若选择本机已有仓库，会自动读取其 remote 与本地 `.git/config` 覆盖。

### 5. 安全写盘、Diff 预览与一键回滚
- 只修改 `~/.gitconfig` 中 `# >>> git-account-manager (managed) >>>` 之间的受控区块，区块外手写配置逐字节保留，并检测受控区块后的覆盖冲突。
- 每次应用前展示全文件行级 Diff，写盘采用**全量备份 → 原子写（`fsync` + `rename`）→ 回读与真实 `git config` 语法校验**，任一步骤失败自动回滚；设置页保留最近 20 份备份支持一键回滚。

### 6. 原生质感界面与多套主题
- 内置 **6 套配色主题**（默认 **液态玻璃 Liquid Glass**，另含暖瓷陶红、冷雾钴蓝、松烟墨绿、暮光紫韵、琥珀羊皮），全部支持 **跟随系统 / 浅色 / 深色** 与丝滑过渡动效。

---

## 工作原理一览

```text
~/.gitconfig                        ← 受控区块：[include] 默认身份 + 逆序 [includeIf] 规则
├── ~/.gitconfig.d/<id>.gitconfig   ← user.name / user.email / commit.gpgsign /
│                                     core.sshCommand / [credential "<proto>://<host>"]
└── ~/.ssh/gam/<id>.sshconfig       ← 该身份专属 Host + IdentityFile + IdentitiesOnly yes
                                      + Match !host ... Include ~/.ssh/config
```

所有配置均使用 Git 与 OpenSSH 原生能力：
- 退出 App 后，终端、VS Code、JetBrains IDE 及任意 Git 客户端均照常自动生效；
- 私钥留在 `~/.ssh`，密码/Token 留在 macOS 钥匙串或 Windows 凭据管理器，导出 JSON 仅含身份规则元数据。

---

## 技术栈与目录结构

- **核心引擎**：Rust (`core/`，零 GUI 依赖，可独立单测与真 Git 对照测试)
- **桌面壳**：Tauri 2 (`src-tauri/`)
- **前端界面**：React 18 + TypeScript + Vite (`src/`)

```text
.
├── core/                  # 纯 Rust 核心引擎（gam-core）
│   ├── src/
│   │   ├── model.rs       # Profile / Credential (HTTPS & SSH) / Rule / Store 模型
│   │   ├── resolver.rs    # 唯一解析真相源（路径规范化、规则评估、协议匹配、来源链）
│   │   ├── renderer.rs    # gitconfig / per-profile sshconfig 生成与区块 splice
│   │   ├── apply.rs       # 备份、fsync 原子写、git 语法校验、自动与历史回滚
│   │   ├── credential.rs  # 系统钥匙串（osxkeychain）密码读写与清理
│   │   ├── scan.rs        # 并发仓库扫描、本地覆盖检测与清理
│   │   ├── ssh.rs         # 私钥枚举、ED25519 生成、直连测试与权限修复
│   │   └── store.rs       # versioned JSON 存储与损坏自动备份
│   └── tests/
│       ├── golden.rs      # 14 条行为契约测试
│       └── against_git.rs # 4 条真实 git / ssh -G 对照测试（含软链接、嵌套覆盖）
├── src-tauri/             # Tauri 2 IPC 桥接与打包配置
├── src/                   # React 前端（总览 / 身份 / 绑定规则 / 仓库 / 预演 / 设置）
├── assets/                # 1024px 应用图标母图
└── docs/                  # 需求文档、交互设计与技术方案
```

---

## 本地开发与构建

### 环境要求
- macOS 13+ 或 Windows 10 / 11（推荐 Git ≥ 2.36 以启用 `hasconfig:remote.*.url` 规则；Windows 推荐安装 Git for Windows + WebView2 Runtime）
- Node.js 20+
- Rust stable 工具链（Windows 需 MSVC Build Tools）

### 运行与打包

```bash
# 安装前端依赖
npm install

# 开发模式启动桌面窗口
npm run tauri dev

# 构建前端 + 打包桌面安装包（macOS: .app/.dmg；Windows: .exe/.msi）
npm run tauri build
```

### 运行测试

```bash
# 运行核心单测 + 真实 git / ssh 对照测试（纯临时目录，不触碰本机真实配置）
cargo test --workspace

# 前端类型检查与构建
npm run build
```

---

## 许可证

MIT License
