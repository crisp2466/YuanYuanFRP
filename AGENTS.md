# YuanYuanFRP —— 项目说明与 AI 上下文提示词

## 一、项目是什么

YuanYuanFRP 是一个**界面美观、资源占用低**的 FRP（Fast Reverse Proxy）桌面客户端，
用 Go + Wails v3 开发，前端是 Vue 3 + TypeScript + Vite。

它不内置、不重新编译 frp 本体，而是**调用外部官方 `frpc` 可执行文件**，并通过内置的
更新器自动下载最新版 `frpc`。frpc 二进制存放在安装目录下的 `frpc/`（主程序 exe 同目录）。

> 设计原则：**不做“把 frp 库嵌入 Go 程序”的方案**；frpc 作为独立进程运行，客户端只负责
> 配置生成、进程管理与日志转发。这样既保持体积小，也方便跟随官方发布节奏更新。

---

## 二、核心功能清单

- **多 Profile 管理**：多个服务端/配置组之间一键切换；支持新建、复制、删除、激活。
- **托盘常驻 + 关闭最小化**：点关闭按钮隐藏到系统托盘，不退出进程；托盘菜单提供
  显示窗口 / 启动 / 停止 / 重启 / 退出。
- **开机自启**：Windows 写注册表 `HKCU\...\CurrentVersion\Run`，Linux 写 systemd user unit。
- **实时日志流**：后端批量缓冲（`LogHub`，容量 1000 条），通过 Wails 事件批量推送到前端。
- **图形化配置生成 + 实时校验**：表单式填写代理配置，后端 `core.ValidateProfile` 实时校验，
  生成标准 frpc TOML。
- **深色模式**：默认深色主题（背景 `#0E111A`），Wails 窗口主题设为 Dark。
- **多语言**：前端 `src/i18n.ts` 提供中英双语。
- **内嵌 frpc 自动更新**：`internal/update` 从 GitHub Releases 拉取最新 frpc，自动安装/提示更新。

---

## 三、技术栈与架构

| 层 | 技术 |
|---|---|
| GUI 框架 | Wails v3（`v3.0.0`），WebView2（Windows）/ WebKitGTK（Linux） |
| 后端 | Go 1.26，`yuanyuanfrp` 模块 |
| 前端 | Vue 3 + TypeScript + Vite |
| 安装器 | 自研 Go 安装器（`installer/`），零外部打包依赖 |
| 进程管理 | `internal/runner`（启动/停止/重启 frpc） |
| 配置存储 | `internal/core`（TOML 读写 + JSON 存储 + 校验） |

### 关键目录

```
app_service.go        # Wails 绑定的核心服务（唯一对外 API 门面）
main.go               # 应用入口：窗口、托盘、事件、单实例
frontend/             # Vue 前端源码
  src/components/     # Dashboard / Sidebar / Tunnels / LogsView / SettingsView / 各种 Modal
internal/
  core/               # 类型、存储、TOML 生成、校验
  runner/             # frpc 进程管理 + 日志缓冲（LogHub）
  update/             # frpc 自动更新器
  autostart/          # 开机自启（Windows/Linux/其他平台桩）
  winshell/           # Windows 快捷方式、Defender 排除项、MessageBox 等
  uninstall/          # 卸载逻辑（--uninstall / --yes）
installer/            # 自研安装器（独立 Go 程序）
  service.go          # 安装/浏览/启动/进度逻辑
  api.go              # GET 路由（/setup/*）
  ui/index.html       # 安装向导（纯静态深色）
scripts/build-setup.sh# 打包安装程序
build/                # Wails 构建配置与图标
```

---

## 四、如何构建

### 前置

- Go 1.26+（本项目自带工具链在 `.tools/go/bin/go.exe`，`go.mod` 声明 `go 1.26.0`）
- Node.js + npm（前端构建）
- Wails v3 CLI（`wails3`）

### 主程序

```bash
# 安装依赖并构建前端，再编译后端
wails3 build            # 产出 bin/yuanyuanfrp.exe
```

### 安装器

```bash
# 需先构建出主程序，脚本会 gzip 压缩后内嵌进安装器
./scripts/build-setup.sh 0.1.0
# 产出 bin/YuanYuanFRP-Setup-0.1.0.exe
```

### 运行 / 调试

```bash
wails3 dev              # 开发模式（前端热更新）
./yuanyuanfrp.exe --minimized    # 启动即最小化到托盘
./yuanyuanfrp.exe --uninstall    # 卸载（交互确认）
./yuanyuanfrp.exe --uninstall --yes   # 静默卸载
```

### 测试

```bash
go test ./...           # 单元测试（core / installer 等）
```

---

## 五、安装器的行为说明

安装器是一个独立 Go 程序，通过 `go:embed` 内嵌：
- 深色向导 UI（欢迎 → 选项 → 进度 → 完成）
- 主程序的 gzip 压缩包（`installer/payload/*.gz`）

**选项页**（对应后端 `InstallOptions`）：

| 选项 | 说明 | 默认 |
|---|---|---|
| 安装位置 | 默认 `%LOCALAPPDATA%\Programs\YuanYuanFRP`，可“浏览…” | 开 |
| 创建桌面快捷方式 | 写 `Desktop\YuanYuanFRP.lnk` | 开 |
| 添加到开始菜单 | 写 `Start Menu\Programs\YuanYuanFRP\` | 开 |
| 添加到 Windows 安全中心排除项 | `Add-MpPreference`（需 UAC 提权） | 开 |
| 安装后立即启动 | 完成后拉起主程序 | 开 |

安装完成后写入卸载注册表键
`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\YuanYuanFRP`，支持
“设置 → 应用”卸载，也支持 `--uninstall` 命令行卸载。

> 已知实现细节（维护时注意）：
> - 安装器前后端通信走 `Assets.Middleware` 拦截 `/setup/*`，**只用 GET + query string**
>   （POST body 经 assetserver 不可靠）。
> - 原生“浏览…”对话框必须**异步**弹出：在 WebView 请求线程里同步调用会卡死，
>   正确做法是 goroutine 弹出 + 前端轮询 `/setup/browse-state`。
> - `OpenFile().SetDirectory(path)` 会先 `GetFileAttributesEx` 校验目录，若目标目录
>   尚不存在会导致对话框不弹出——必须先取一个**真实存在**的祖先目录再传入。

---

## 六、AI 上下文提示词（可直接粘贴使用）

```
你正在维护 YuanYuanFRP，一个用 Go + Wails v3 开发的轻量 FRP 桌面客户端。

【定位与约束】
- 前端 Vue 3 + TypeScript + Vite，后端 Go 1.26，GUI 框架 Wails v3。
- 不要用 Go 库重新编译或内嵌 frp；frpc 作为外部官方二进制运行，
  由 internal/update 自动下载更新，存放在主程序 exe 同目录的 frpc/ 下。
- 界面要求美观、资源占用低；默认深色主题（背景 #0E111A）。
- 中文环境：股票/涨跌红涨绿跌等金融惯例（若涉及）按中国习惯。

【核心模块】
- app_service.go：Wails 绑定服务的唯一门面（GetState/SaveProfile/Start/Stop/
  UpdateSettings/CheckForUpdate/...）。
- internal/core：Profile/Settings 类型、JSON 存储、TOML 生成、ValidateProfile 校验。
- internal/runner：frpc 进程生命周期 + LogHub（批量缓冲 1000 条，事件推送给前端）。
- internal/update：frpc 更新器。
- internal/autostart：开机自启（Windows 注册表 Run / Linux systemd user）。
- internal/winshell：Windows 快捷方式、Defender 排除项等。
- internal/uninstall：卸载逻辑（--uninstall / --yes）。
- installer/：自研 Windows 安装器（独立 Go 程序，内嵌主程序 gzip 与深色向导 UI）。

【安装器关键约定】
- 前后端通信走 Assets.Middleware 的 /setup/*，只用 GET + query string。
- 原生文件夹选择对话框必须异步弹出（goroutine + 前端轮询 browse-state），
  不能同步调用。
- SetDirectory 前必须先定位真实存在的祖先目录，否则对话框会因
  GetFileAttributesEx 校验失败而不弹出。

【构建】
- 主程序：wails3 build（先装前端依赖、构建，再编译后端）。
- 安装器：./scripts/build-setup.sh <版本号>（依赖 bin/yuanyuanfrp.exe）。
- 测试：go test ./...。
- 工具链位于 .tools/（本地开发，不入库）。

【风格】
- 代码注释、提交信息用中文与英文均可，保持与现有代码一致。
- 修改前先读相关文件，尽量复用已有类型与工具函数，不要重复造轮子。
```

---

## 七、快速维护备忘

- 新增一个前端页面 → 在 `frontend/src/components/` 建组件，`Sidebar.vue` 加导航，
  需要数据时在 `app_service.go` 加方法（Wails 会自动生成 TS 绑定）。
- 新增校验规则 → `internal/core/validation.go`。
- 改 frpc 下载/更新逻辑 → `internal/update/update.go`。
- 改安装器选项 → `installer/service.go` 的 `InstallOptions` + `installer/ui/index.html`。
- 改卸载逻辑 → `internal/uninstall/uninstall_windows.go`。
