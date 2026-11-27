# YuanYuanFRP

一个界面美观、资源占用低的 [FRP](https://github.com/fatedier/frp) 桌面客户端。

基于 **Tauri 2 (Rust) + Vue 3 + TypeScript** 开发。它不重新编译、不内嵌 frp，
而是调用**外部官方 `frpc` 进程**，并通过内置更新器自动跟随官方发布节奏更新。

> 💡 设计原则：保持客户端轻量，frpc 作为独立进程运行，客户端只负责配置生成、进程管理与日志转发。

---

## ✨ 功能特性

- 🗂 **多 Profile 管理** —— 多个服务端/配置组一键切换，支持新建、复制、删除、激活
- 📌 **托盘常驻 + 关闭最小化** —— 关闭窗口隐藏到系统托盘，不退出进程
- 🚀 **开机自启** —— Windows 写注册表 `Run`
- 📜 **实时日志流** —— 后端批量缓冲（200ms 一批）、事件推送，前端流畅滚动展示
- 🧩 **图形化配置 + 实时校验** —— 表单式填写，后端实时校验并生成标准 frpc TOML
- 🌙 **深色模式** —— 默认深色主题，无边框自绘标题栏
- 🌐 **多语言** —— 中英双语
- ⬇️ **frpc 下载进度 + 国内加速源** —— 实时进度条，默认走国内镜像，失败自动回退官方源
- 🔄 **内嵌 frpc 自动更新** —— 从 GitHub Releases 自动下载、校验（SHA256）、解压、替换

---

## 🖼 截图

> 待补充：请在此处放置应用截图。

```text
screenshots/
├── dashboard.png   # 总览 / 仪表盘
├── tunnels.png     # 隧道配置
├── logs.png        # 实时日志
└── settings.png    # 设置页
```

---

## 🚀 快速开始

### 环境要求

- **Node.js** 18+
- **Rust** 1.77+（Windows 推荐 `x86_64-pc-windows-msvc`）
- Windows 额外需要 **WebView2 Runtime**（Win11 自带）

### 开发

```bash
cd frontend && npm install          # 安装前端依赖
cd ../src-tauri
cargo tauri dev                     # 或 npx tauri dev
```

### 打包

```bash
cd src-tauri
cargo tauri build                   # 产出安装包与免安装 exe
# 产物：src-tauri/target/release/bundle/nsis/YuanYuanFRP_0.1.0_x64-setup.exe
```

### 卸载

```bash
# 图形化：设置 → 应用 → YuanYuanFRP → 卸载
# 命令行：
"%LOCALAPPDATA%\YuanYuanFRP\yuanyuanfrp.exe" --uninstall --yes
```

---

## 🧱 技术栈

| 层 | 技术 |
|---|---|
| 应用框架 | [Tauri 2](https://tauri.app) |
| 后端 | Rust（tokio / reqwest / serde） |
| 前端 | Vue 3 + TypeScript + Vite + naive-ui |
| 打包 | Tauri NSIS（per-user 安装，无需管理员） |

---

## 🗂 项目结构

```
.
├── frontend/                  # Vue 前端
│   ├── src/
│   │   ├── api.ts             # Tauri invoke / event 封装（含浏览器预览 mock）
│   │   ├── store.ts           # 全局状态
│   │   └── components/        # TitleBar / Sidebar / Dashboard / Tunnels / Logs / Settings
│   └── dist/                  # 构建产物（被打包进 exe）
├── src-tauri/
│   ├── src/
│   │   ├── lib.rs             # 应用装配：窗口、托盘、日志推送、进程监控
│   │   ├── commands.rs        # 暴露给前端的 Tauri 命令
│   │   ├── app.rs             # 共享状态（store / runner / updater / logs）
│   │   ├── types.rs           # 数据模型（camelCase over the bridge）
│   │   ├── store.rs           # 配置持久化（%APPDATA%\cn.yuanyuan.frp）
│   │   ├── runner.rs          # frpc 进程生命周期
│   │   ├── loghub.rs          # 日志环形缓冲 + 批量推送
│   │   ├── update.rs          # frpc 下载/校验/解压（多镜像回退）
│   │   ├── validation.rs      # 配置校验
│   │   ├── toml.rs            # frpc TOML 渲染
│   │   ├── autostart.rs       # 注册表 Run 项
│   │   └── uninstall.rs       # --uninstall 命令行卸载
│   ├── capabilities/          # 权限声明
│   ├── windows/hooks.nsi      # 安装器自定义钩子（Defender 排除项等）
│   └── tauri.conf.json
└── README.md
```

---

## 🔧 配置与数据

| 路径 | 内容 |
|---|---|
| `%APPDATA%\cn.yuanyuan.frp\profiles.json` | 所有配置组 |
| `%APPDATA%\cn.yuanyuan.frp\settings.json` | 应用设置 |
| `%APPDATA%\cn.yuanyuan.frp\active.json` | 当前激活的配置 |
| `%APPDATA%\cn.yuanyuan.frp\toml\<id>.toml` | 运行时生成的 frpc 配置 |
| `<安装目录>\bin\frpc.exe` | 托管的 frpc 二进制 |

---

## 📦 安装包说明

安装器为 Tauri NSIS，默认 **per-user 安装**（`%LOCALAPPDATA%\YuanYuanFRP`，无需管理员）：

- ✅ 创建桌面快捷方式
- ✅ 创建开始菜单项
- ✅ 卸载时勾选「删除应用程序数据」可清除配置与 frpc 缓存（旧版数据会自动迁移到新目录）
- ⚠️ Windows 安全中心排除项：安装后自动尝试添加（需要管理员权限；per-user 安装不提权，失败会被静默忽略，不影响使用）

---

## 📄 许可证

[MIT](./LICENSE) © 2026 eardog
