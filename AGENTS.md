# AGENTS.md — YuanYuanFRP 常驻 AI 指令

> 本文件每次会话自动加载，是本项目的权威上下文，优先级高于一般经验。`README.md` 只面向用户。
> 用简体中文回复。不要复述本文件；直接做事。

## 0. 工作方式

1. 改功能/修 bug 前，先读相关文件确认现状，再做最小改动；不要凭印象重写。
2. 复用已有类型、函数、命令注册和事件通道；不要重复造轮子，不要轻易加依赖。
3. **不验证不说完成**：Rust 改动至少跑构建；UI 改动必须在真实窗口/托盘中验证；安装/卸载改动用静默安装卸载验证。
4. 未经明确要求，不要 `commit` / `push` / 新建文档。用户说“push”才 push。
5. 用户明确覆盖某条约束时按用户做，但简短说明风险；本文件硬约束默认不可违反。
6. 不打印、不回显 token；不要把用户配置上传到任何外部服务。

---

## 1. 硬约束

- 技术栈固定：**Tauri 2（Rust）+ Vue 3 + TypeScript + Vite + naive-ui + NSIS（per-user）**。
- **不内嵌、不重新编译 frp**。frpc 是独立官方二进制，由 `update.rs` 从 GitHub Releases 下载、SHA256 校验、解压到 `<安装目录>\bin\frpc.exe`（主程序 exe 同目录），并通过 `frpc -v` 自检。
- 配置目录固定为 **`%APPDATA%\cn.yuanyuan.frp`**。旧目录 `%APPDATA%\YuanYuanFRP` 需在启动时迁移，卸载“删除应用程序数据”需同时清新旧目录。
- 前后端字段统一 **camelCase**（Rust `serde(rename_all = "camelCase")`）。`localIP` 是特例：显式 `rename = "localIP"` + `alias = "localIp"`。
- 关闭窗口 = 隐藏到托盘，不是退出；单实例启动要把已有窗口显示出来。
- 主题支持 `dark` / `light` / `system`，由 `frontend/src/store.ts` 的 `resolvedTheme` 作为单一真源，同步 CSS 变量、naive-ui 与 `localStorage`；`index.html` 首帧前恢复缓存，防闪色。**不要只改某一处。**
- 隧道 `disabled` 只影响生成与校验：保留在 Profile 中，但不写进 `toml/<id>.toml`，不会被发布。
- frpc 意外退出后 5 秒自动重连；手动停止（标记 `user_stopped`）不重连。
- frpc 下载默认 `ghproxy`，失败回退 GitHub；镜像列表在 `update.rs::GHPROXY_PREFIXES`，设置值为 `github` / `ghproxy`。
- 配置校验允许空隧道列表，先建配置再加隧道；不要恢复“至少一个隧道”的硬校验。
- Defender 排除项需要管理员权限，per-user 安装不提权，失败静默即可；不要改成强制管理员安装。

---

## 2. 真源与代码地图

| 关注点 | 真源 / 位置 |
|---|---|
| 应用装配、托盘、窗口图标、日志泵、进程监控、启动任务 | `src-tauri/src/lib.rs` |
| 命令行卸载入口 | `src-tauri/src/main.rs` → `uninstall.rs` |
| Tauri 命令注册 | `lib.rs` 的 `generate_handler!` |
| 前端调用封装 | `frontend/src/api.ts` |
| 全局状态、主题、错误提示 | `frontend/src/store.ts` |
| 数据模型与常量 | `src-tauri/src/types.rs` |
| 配置读写 | `src-tauri/src/store.rs` |
| frpc 进程生命周期 | `src-tauri/src/runner.rs` |
| 日志环形缓冲 | `src-tauri/src/loghub.rs` |
| frpc 下载/校验/解压 | `src-tauri/src/update.rs` |
| 配置校验 / TOML 渲染 | `src-tauri/src/validation.rs` / `toml.rs` |
| 开机自启 | `src-tauri/src/autostart.rs`（HKCU Run） |
| 窗口与 NSIS 配置 | `src-tauri/tauri.conf.json` |
| 安装/卸载钩子 | `src-tauri/windows/hooks.nsi` |
| 图标资源 | `src-tauri/icons/` + `frontend/public/icon.png` |
| 图标缓存刷新 | `src-tauri/build.rs` 的 `rerun-if-changed=icons` |
| 界面组件 | `frontend/src/components/`：`TitleBar` / `Sidebar` / `Dashboard` / `Tunnels` / `LogsView` / `SettingsView` / `ProfileModal` / `ProxyModal` |
| 多语言 | `frontend/src/i18n.ts`（中英双语） |

---

## 3. 数据契约

### 文件路径

| 路径 | 内容 |
|---|---|
| `%APPDATA%\cn.yuanyuan.frp\profiles.json` | 所有 Profile |
| `%APPDATA%\cn.yuanyuan.frp\settings.json` | 应用设置 |
| `%APPDATA%\cn.yuanyuan.frp\active.json` | 当前激活的 Profile |
| `%APPDATA%\cn.yuanyuan.frp\toml\<id>.toml` | 运行时生成的 frpc 配置 |
| `<安装目录>\bin\frpc.exe` | 托管的 frpc 二进制 |

### 设置字段

`language`、`theme`、`closeToTray`、`autoStart`、`autoConnect`、`autoUpdate`、`startMinimized`、`frpcSource`、`autoReconnect`。
默认值：`theme = "dark"`、`frpcSource = "ghproxy"`、`autoUpdate = true`、`autoReconnect = true`。

### 桥接

- 命令：`get_state`、`save_profile`、`delete_profile`、`duplicate_profile`、`activate_profile`、`start`、`stop`、`restart`、`get_logs`、`clear_logs`、`validate_profile`、`update_settings`、`check_for_update`、`install_update`、`hide_window`、`show_window`、`quit`、`open_config_file`。
- 事件：`state:changed`（`AppState`）、`logs:batch`（`LogEntry[]`）、`update:progress`（`DownloadProgress`）。
- 新增命令必须同时改 `commands.rs`、`lib.rs::generate_handler!`、`api.ts`，缺一不可。

---

## 4. 改动路由

| 需求 | 改哪里 | 注意 |
|---|---|---|
| 新增页面 | `components/` → `Sidebar.vue` → 命令与 `api.ts` | 保持无边框窗口 drag region 不被按钮吞掉 |
| 新增校验规则 | `validation.rs` | 允许空隧道；禁用隧道跳过 |
| 改 TOML 输出 | `toml.rs` | 字段变化同步 `types.rs` 与前端类型 |
| 改下载/镜像 | `update.rs` | 保留镜像回退、SHA256、进度事件、`frpc -v` 自检 |
| 改安装/卸载 | `tauri.conf.json` + `hooks.nsi` + `uninstall.rs` | 清 Defender 排除项与旧配置残留 |
| 改主题 | `store.ts` + `styles.css` + `index.html` | `resolvedTheme` 是唯一真源，即时生效且持久化 |
| 改图标 | `icons/` + `frontend/public/icon.png` | 保留 32×32 原生尺寸；`build.rs` 已声明重构建 |
| 改表格布局 | 对应 Vue 组件 | 固定列宽 + `minmax(0, fr)` + 文本省略，避免表头错位 |

---

## 5. 构建与验证

```bash
# 开发
cd frontend && npm install
cd ../src-tauri && cargo tauri dev

# 打包
cd src-tauri && cargo tauri build
# 产物在 target/release/bundle/nsis/，发布副本为项目根目录：
# YuanYuanFRP-Setup-0.1.0.exe
```

验证清单：frpc 下载与自检、隧道启用/禁用、打开配置文件、主题三态切换即时生效、托盘显示/退出、断线 5 秒重连、卸载勾选删除应用数据。

环境坑（不要当成代码 bug）：

- Windows GNU 工具链：`crate-type` 只能 `["rlib"]`，否则 `export ordinal too large`；必须 `+crt-static`；`cargo test` 可能报 `STATUS_ENTRYPOINT_NOT_FOUND`，以实际 exe 为准。
- Release 配置故意用 `lto = "thin"`、`opt-level = "s"`；不要改回 full LTO（构建极慢）。
- NSIS 静默参数 `/S` 在 Git Bash 会被 MSYS 转成路径，必须用 PowerShell 原生调用，否则会得到假阴性。
- 图形卸载器在无头环境不弹窗、秒退 0，不要靠 GUI 判断卸载是否生效。

---

## 6. 不要回退的已修复问题

- 配置目录从 `YuanYuanFRP` 迁到 `cn.yuanyuan.frp`，否则卸载“删除应用数据”无效；保留迁移与旧目录清理。
- 无边框窗口不能依赖 exe 图标资源，必须显式 `window.set_icon()` 与 `TrayIconBuilder::icon()`，且用 32×32 PNG。
- `localIP` 的 serde rename/alias 不能删。
- frpc 输出含 ANSI 色码，日志层需剥离；TOML 里需关掉颜色输出。
- 表格列错位与设置页“行为”区域行距/对齐已修复，改动时保留现有卡片结构与固定列宽。
- 隧道页右上角“打开配置文件”需先刷新 TOML，再打开记事本或在资源管理器中选中。
- 禁用隧道只跳过渲染与校验，不要从 Profile 中删除。
- 卸载器“删除配置文件/应用程序数据”必须真正删除 `%APPDATA%\cn.yuanyuan.frp` 与旧版残留。

---

## 7. 交付标准

- 修一个功能要修到底：UI、状态、持久化、事件、安装/卸载路径都要自洽。
- 不写“应该可以”“理论上生效”这类结论；给出实际验证结果或未验证项。
- 用户重视界面细节和真实可用性；布局、主题、托盘、图标、卸载这类改动必须真机看效果，不接受只改代码。
- 回复简短、直接，说明改了哪些文件、验证了什么、还剩什么风险。
