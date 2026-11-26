# YuanYuanFRP

一个界面美观、资源占用低的 [FRP](https://github.com/fatedier/frp) 桌面客户端。

基于 **Go + Wails v3** 开发，前端 **Vue 3 + TypeScript + Vite**。它不重新编译、不内嵌 frp，
而是调用**外部官方 `frpc` 进程**，并通过内置更新器自动跟随官方发布节奏更新。

> 💡 设计原则：保持客户端轻量，frpc 作为独立进程运行，客户端只负责配置生成、进程管理与日志转发。

---

## ✨ 功能特性

- 🗂 **多 Profile 管理** —— 多个服务端/配置组一键切换，支持新建、复制、删除、激活
- 📌 **托盘常驻 + 关闭最小化** —— 关闭窗口隐藏到系统托盘，不退出进程
- 🚀 **开机自启** —— Windows 写注册表 `Run`，Linux 写 systemd user unit
- 📜 **实时日志流** —— 后端批量缓冲、事件推送，前端流畅滚动展示
- 🧩 **图形化配置 + 实时校验** —— 表单式填写，后端实时校验并生成标准 frpc TOML
- 🌙 **深色模式** —— 默认深色主题
- 🌐 **多语言** —— 中英双语
- 🔄 **内嵌 frpc 自动更新** —— 从 GitHub Releases 自动下载、更新 frpc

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

### 从源码构建

```bash
# 1. 安装前端依赖并构建，再编译后端（需先安装 Wails v3 CLI）
wails3 build
# 产出 bin/yuanyuanfrp.exe
```

### 构建 Windows 安装器

```bash
# 需先构建出主程序，脚本会 gzip 压缩后内嵌进安装器
./scripts/build-setup.sh 0.1.0
# 产出 bin/YuanYuanFRP-Setup-0.1.0.exe
```

### 运行 / 调试

```bash
wails3 dev                              # 开发模式（前端热更新）
./yuanyuanfrp.exe --minimized           # 启动即最小化到托盘
./yuanyuanfrp.exe --uninstall           # 卸载（交互确认）
./yuanyuanfrp.exe --uninstall --yes     # 静默卸载
```

### 测试

```bash
go test ./...
```

---

## 🧱 技术栈

| 层 | 技术 |
|---|---|
| GUI 框架 | [Wails v3](https://wails.io) |
| 后端 | Go 1.26 |
| 前端 | Vue 3 + TypeScript + Vite |
| 安装器 | 自研 Go 安装器（零外部打包依赖） |

---

## 🗂 项目结构

```
.
├── app_service.go        # Wails 绑定的核心服务（唯一对外 API 门面）
├── main.go               # 应用入口：窗口、托盘、事件、单实例
├── frontend/             # Vue 前端源码
│   └── src/components/   # Dashboard / Sidebar / Tunnels / LogsView / SettingsView ...
├── internal/
│   ├── core/             # 类型、存储、TOML 生成、校验
│   ├── runner/           # frpc 进程管理 + 日志缓冲（LogHub）
│   ├── update/           # frpc 自动更新器
│   ├── autostart/        # 开机自启（Windows / Linux）
│   ├── winshell/         # Windows 快捷方式、Defender 排除项等
│   └── uninstall/        # 卸载逻辑
├── installer/            # 自研 Windows 安装器（独立 Go 程序）
├── scripts/build-setup.sh# 打包安装程序
└── build/                # Wails 构建配置与图标
```

---

## 📦 安装器

安装器提供以下可选项（安装向导中勾选）：

| 选项 | 说明 | 默认 |
|---|---|---|
| 安装位置 | 默认 `%LOCALAPPDATA%\Programs\YuanYuanFRP`，支持“浏览…” | — |
| 创建桌面快捷方式 | 写 `Desktop\YuanYuanFRP.lnk` | ✅ |
| 添加到开始菜单 | 写 `Start Menu\Programs\YuanYuanFRP\` | ✅ |
| 添加到安全中心排除项 | `Add-MpPreference`（需 UAC 提权） | ✅ |
| 安装后立即启动 | 完成后拉起主程序 | ✅ |

安装完成后写入卸载注册表键，支持系统“设置 → 应用”卸载，也支持 `--uninstall` 命令行卸载。

---

## 📄 许可证

[MIT](./LICENSE) © 2026 eardog
