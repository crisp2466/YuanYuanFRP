package main

import (
	"embed"
	"flag"
	"log"
	"os"

	"github.com/wailsapp/wails/v3/pkg/application"
	"github.com/wailsapp/wails/v3/pkg/events"

	"yuanyuanfrp/internal/core"
	"yuanyuanfrp/internal/uninstall"
)

//go:embed all:frontend/dist
var assets embed.FS

//go:embed build/appicon.png
var appIcon []byte

func init() {
	application.RegisterEvent[core.AppState]("state:changed")
	application.RegisterEvent[[]core.LogEntry]("logs:batch")
	application.RegisterEvent[core.DownloadProgress]("update:progress")
}

func main() {
	minimized := flag.Bool("minimized", false, "start hidden to the system tray")
	uninstallMode := flag.Bool("uninstall", false, "uninstall YuanYuanFRP")
	assumeYes := flag.Bool("yes", false, "skip the uninstall confirmation prompt")
	flag.Parse()

	if *uninstallMode {
		os.Exit(uninstall.Run(*assumeYes))
	}

	svc, err := NewAppService()
	if err != nil {
		log.Fatal(err)
	}

	app := application.New(application.Options{
		Name:        "YuanYuanFRP",
		Description: "A lightweight visual FRP client",
		Icon:        appIcon,
		Services: []application.Service{
			application.NewService(svc),
		},
		Assets: application.AssetOptions{
			Handler: application.AssetFileServerFS(assets),
		},
		SingleInstance: &application.SingleInstanceOptions{UniqueID: "cn.yuanyuan.frp"},
		Windows: application.WindowsOptions{
			DisableQuitOnLastWindowClosed: true,
		},
		Linux: application.LinuxOptions{
			DisableQuitOnLastWindowClosed: true,
			ProgramName:                   "yuanyuanfrp",
		},
		Mac: application.MacOptions{
			ApplicationShouldTerminateAfterLastWindowClosed: false,
		},
		OnShutdown: func() {
			_ = svc.ServiceShutdown()
		},
	})

	window := app.Window.NewWithOptions(application.WebviewWindowOptions{
		Name:             "main",
		Title:            "YuanYuanFRP",
		Width:            1000,
		Height:           640,
		MinWidth:         840,
		MinHeight:        560,
		Frameless:        true,
		Hidden:           true,
		BackgroundColour: application.NewRGB(14, 17, 26),
		URL:              "/",
	})

	svc.Bind(app, window)

	tray := app.SystemTray.New()
	tray.SetIcon(appIcon)
	tray.SetLabel("YuanYuanFRP")
	tray.OnClick(func() {
		svc.ShowWindow()
	})
	tray.SetMenu(buildTrayMenu(app, svc, core.StatusStopped))

	app.Event.OnApplicationEvent(events.Common.ApplicationStarted, func(e *application.ApplicationEvent) {
		startHidden := *minimized || svc.store.Settings().StartMinimized
		if !startHidden {
			window.Center()
			window.Show()
			window.Focus()
		}
	})

	window.RegisterHook(events.Common.WindowClosing, func(e *application.WindowEvent) {
		window.Hide()
		e.Cancel()
		svc.logs.SetVisible(false)
	})
	window.OnWindowEvent(events.Common.WindowMinimise, func(e *application.WindowEvent) {
		window.Hide()
	})

	app.Event.On("state:changed", func(e *application.CustomEvent) {
		state, ok := e.Data.(core.AppState)
		if !ok {
			return
		}
		label := "YuanYuanFRP"
		if state.Running {
			label = "YuanYuanFRP · 运行中"
		} else if state.Status == core.StatusError {
			label = "YuanYuanFRP · 异常"
		}
		tray.SetLabel(label)
		tray.SetMenu(buildTrayMenu(app, svc, state.Status))
	})

	err = app.Run()
	if err != nil {
		log.Fatal(err)
	}
}

func buildTrayMenu(app *application.App, svc *AppService, status string) *application.Menu {
	menu := app.NewMenu()
	menu.Add("显示窗口").OnClick(func(ctx *application.Context) {
		svc.ShowWindow()
	})
	menu.AddSeparator()
	if status == core.StatusRunning {
		menu.Add("停止").OnClick(func(ctx *application.Context) {
			_ = svc.Stop()
		})
	} else {
		menu.Add("启动").OnClick(func(ctx *application.Context) {
			_ = svc.Start()
		})
	}
	menu.Add("重启").OnClick(func(ctx *application.Context) {
		_ = svc.Restart()
	})
	menu.AddSeparator()
	menu.Add("退出").OnClick(func(ctx *application.Context) {
		app.Quit()
	})
	return menu
}
