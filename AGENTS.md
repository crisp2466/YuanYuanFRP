# YuanYuanFRP —— 项目说明与 AI 上下文提示词

## 一、项目是什么

YuanYuanFRP 是一个**界面美观、资源占用低**的 FRP（Fast Reverse Proxy）桌面客户端，
基于 **Tauri 2（Rust 后端）+ Vue 3 + TypeScript**。

它不内置、不重新编译 frp 本体，而是**调用外部官方 `frpc` 可执行文件**，并通过内置的
更新器自动下载最新版 `frpc`。frpc 二进制存放在安装目录下的 `frpc/`（主程序 exe 同目录）。

> 设计原则：**不做"把 frp 库嵌入客户端"的方案**；frpc 作为独立进程运行，客户端只负责
> 配置生成、进程管理与日志转发。这样既保持体积小，也方便跟随官方发布节奏更新。

---

## 二、核心功能清单

- **多 Profile 管理**：多个服务端/配置组之间一键切换；支持新建、复制、删除、激活。
- **托盘常驻 + 关闭最小化**：点关闭按钮隐藏到系统托盘，不退出进程；托盘菜单提供
  显示窗口 / 启动 / 停止 / 重启 / 退出。
- **开机自启**：Windows 写注册表 `HKCU\...\CurrentVersion\Run`。
- **实时日志流**：`LogHub` 环形缓冲（容量 1000），后台每 200ms 取一批推给前端。
- **图形化配置生成 + 实时校验**：表单式填写，后端 `validation::validate_profile` 校验，
  生成标准 frpc TOML。
- **深色模式 + 无边框自绘标题栏**：`decorations: false`，前端 `TitleBar.vue` 自绘。
- **多语言**：前端 `src/i18n.ts` 提供中英双语。
- **frpc 下载进度 + 国内加速源**：实时进度条；默认 ghproxy 镜像，失败回退 GitHub 直连。
- **frpc 自动更新**：GitHub Releases → 多镜像下载 → SHA256 校验 → 解压替换。

---

## 三、技术栈与架构

| 层 | 技术 |
|---|---|
| 应用框架 | Tauri 2（wry + tao + WebView2） |
| 后端 | Rust（tokio / reqwest / serde / zip / flate2 / sha2） |
| 前端 | Vue 3 + TypeScript + Vite + naive-ui + lucide 图标 |
| 打包 | Tauri NSIS（per-user 安装） |

### 关键模块

```
src-tauri/src/
  lib.rs         应用装配：窗口、托盘、日志泵、进程监控、启动任务
  commands.rs    暴露给前端的 Tauri 命令（get_state / start / stop / ...）
  app.rs         共享状态：Store / Runner / Updater / LogHub / RuntimeInfo
  types.rs       数据模型（serde camelCase，与前端 TS 接口一一对应）
  store.rs       profiles.json / settings.json / active.json 的读写
  runner.rs      frpc 进程生命周期（spawn / kill / 自退出检测）
  loghub.rs      日志环形缓冲 + 批量取批
  update.rs      frpc 下载（多镜像回退）+ 进度回调 + 校验 + 解压
  validation.rs  配置校验
  toml.rs        frpc TOML 渲染
  autostart.rs   注册表 Run 项
  uninstall.rs   --uninstall 命令行卸载
frontend/src/
  api.ts         Tauri invoke / listen 封装（非 Tauri 环境走 mock）
  store.ts       全局状态 + 统一错误提示
  components/    TitleBar / Sidebar / Dashboard / Tunnels / LogsView / SettingsView / 弹窗
```

### 事件与命令

前端 → 后端：`invoke("get_state" | "save_profile" | "start" | "stop" | ...)`
后端 → 前端：
- `state:changed` → 完整 `AppState` 快照
- `logs:batch` → `LogEntry[]`
- `update:progress` → `DownloadProgress`

---

## 四、构建

```bash
# 开发
cd frontend && npm install
cd ../src-tauri && cargo tauri dev

# 打包（NSIS 安装包 + exe）
cd src-tauri && cargo tauri build
# 产物：target/release/bundle/nsis/YuanYuanFRP_0.1.0_x64-setup.exe
```

### Windows + GNU 工具链的坑（若用 x86_64-pc-windows-gnu）

1. `crate-type` **不能包含 `cdylib`**：GNU ld 有 65535 导出序号上限，链接会报
   `export ordinal too large`。桌面端用 `["rlib"]` 即可。
2. 必须开 `-C target-feature=+crt-static`（已写入 `src-tauri/.cargo/config.toml`），
   否则 exe 依赖 `libgcc_s_seh-1.dll` / `libwinpthread-1.dll`，在用户机器上起不来。
3. `cargo test` 的测试 harness 在该工具链下可能报 `STATUS_ENTRYPOINT_NOT_FOUND`，
   属环境限制；功能验证以实际运行 exe 为准。

---

## 五、AI 上下文提示词（可直接粘贴使用）

```
你正在维护 YuanYuanFRP，一个用 Tauri 2 (Rust) + Vue 3 开发的轻量 FRP 桌面客户端。

【定位与约束】
- 后端 Rust（src-tauri/），前端 Vue 3 + TypeScript + Vite（frontend/）。
- 不要用 Rust/Go 库内嵌 frp；frpc 作为外部官方二进制运行，
  由 update.rs 自动下载更新，存放在主程序 exe 同目录的 frpc/ 下。
- 界面要求美观、资源占用低；默认深色主题，无边框自绘标题栏。

【核心模块】
- src-tauri/src/lib.rs：应用装配（窗口、托盘、日志泵、进程监控）
- commands.rs：Tauri 命令；app.rs：共享状态
- store.rs：配置持久化；runner.rs：frpc 进程；loghub.rs：日志批推
- update.rs：frpc 下载（多镜像回退 + 进度）；validation.rs：校验；toml.rs：配置生成
- frontend/src/api.ts：invoke/listen 封装；store.ts：全局状态

【关键约定】
- 前后端数据字段用 camelCase（Rust 侧 serde rename_all）。
- 下载进度通过 update:progress 事件推送，前端 installUpdate 不阻塞。
- 关闭窗口 = 隐藏到托盘（on_window_event 里 prevent_close）。
- 配置校验允许空隧道列表（先建配置、后加隧道）。

【构建】
- 开发：cd src-tauri && cargo tauri dev
- 打包：cd src-tauri && cargo tauri build（产出 NSIS 安装包）
- 若用 GNU 工具链：crate-type 不能有 cdylib，且必须 crt-static。

【风格】
- 修改前先读相关文件，复用已有类型与工具函数，不重复造轮子。
```

---

## 六、快速维护备忘

- 新增前端页面 → `frontend/src/components/` 建组件，`Sidebar.vue` 加导航，
  需要数据时在 `commands.rs` 加命令并在此处 `invoke_handler!` 注册。
- 新增校验规则 → `src-tauri/src/validation.rs`。
- 改 frpc 下载/更新 → `src-tauri/src/update.rs`（镜像列表 `GHPROXY_PREFIXES`）。
- 改安装器行为 → `src-tauri/tauri.conf.json` 的 `bundle.windows.nsis`
  + `src-tauri/windows/hooks.nsi`。
- 改卸载逻辑 → `src-tauri/src/uninstall.rs`。
