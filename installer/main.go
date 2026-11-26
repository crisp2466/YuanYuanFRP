//go:build windows

// Command installer builds the YuanYuanFRP Windows setup executable.
//
// The setup program embeds a compressed copy of the application, serves a
// small local UI through the Wails asset server and performs the installation
// itself: copying files, creating shortcuts, registering the uninstaller and
// optionally adding a Windows Security exclusion.
package main

import (
	"embed"
	"errors"
	"flag"
	"io/fs"
	"log"
	"os"
	"strings"

	"github.com/wailsapp/wails/v3/pkg/application"
)

// setupVersion is replaced at build time via -X main.setupVersion.
var setupVersion = "1.0.0"

//go:embed all:ui
var uiFiles embed.FS

//go:embed icon.png
var appIcon []byte

// payloadFS holds the compressed application. The directory is only populated
// by scripts/build-setup.sh, so a fresh checkout still compiles.
//
//go:embed all:payload
var payloadFS embed.FS

// loadPayload returns the compressed application binary.
func loadPayload() ([]byte, error) {
	entries, err := fs.ReadDir(payloadFS, "payload")
	if err != nil {
		return nil, err
	}
	for _, entry := range entries {
		if entry.IsDir() || !strings.HasSuffix(entry.Name(), ".gz") {
			continue
		}
		return fs.ReadFile(payloadFS, "payload/"+entry.Name())
	}
	return nil, errors.New("安装包缺少程序文件，请先运行 scripts/build-setup.sh")
}

func main() {
	step := flag.String("step", "", "open the wizard at a specific page (development)")
	silent := flag.Bool("silent", false, "install without the wizard and exit")
	dir := flag.String("dir", "", "install directory used with --silent")
	noDesktop := flag.Bool("no-desktop-shortcut", false, "skip the desktop shortcut (--silent)")
	noStartMenu := flag.Bool("no-start-menu", false, "skip the Start Menu shortcut (--silent)")
	defender := flag.Bool("defender", false, "add a Windows Security exclusion (--silent, requires elevation)")
	launch := flag.Bool("launch", false, "start the application after a silent install")
	flag.Parse()

	payload, err := loadPayload()
	if err != nil {
		if *silent {
			writeLog(err.Error())
			os.Exit(2)
		}
		log.Fatal(err)
	}

	if *silent {
		opts := InstallOptions{
			Dir:               *dir,
			DesktopShortcut:   !*noDesktop,
			StartMenu:         !*noStartMenu,
			DefenderExclusion: *defender,
			LaunchAfter:       *launch,
		}
		if opts.Dir == "" {
			opts.Dir = defaultInstallDir()
		}
		setup := NewSetup(payload, setupVersion)
		os.Exit(setup.RunSilent(opts))
	}

	uiRoot, err := fs.Sub(uiFiles, "ui")
	if err != nil {
		log.Fatal(err)
	}

	startURL := "/"
	if *step != "" {
		startURL = "/?step=" + *step
	}

	setup := NewSetup(payload, setupVersion)

	app := application.New(application.Options{
		Name:        "YuanYuanFRP 安装程序",
		Description: "YuanYuanFRP setup",
		Icon:        appIcon,
		SingleInstance: &application.SingleInstanceOptions{
			UniqueID: "cn.yuanyuan.frp.setup",
		},
		Assets: application.AssetOptions{
			Handler:        application.AssetFileServerFS(uiRoot),
			Middleware:     setup.API,
			DisableLogging: true,
		},
		Windows: application.WindowsOptions{
			DisableQuitOnLastWindowClosed: true,
		},
	})

	// Keep the wizard comfortably inside the work area: high-DPI laptops
	// report a small logical screen, and a fixed size would overflow it.
	width, height := 660, 620
	if screen := app.Screen.GetPrimary(); screen != nil {
		if area := screen.WorkArea; area.Width > 0 && area.Height > 0 {
			if limit := int(float64(area.Width) * 0.86); width > limit {
				width = limit
			}
			if limit := int(float64(area.Height) * 0.86); height > limit {
				height = limit
			}
		}
	}
	if width < 520 {
		width = 520
	}
	if height < 500 {
		height = 500
	}

	window := app.Window.NewWithOptions(application.WebviewWindowOptions{
		Title:            "YuanYuanFRP 安装程序",
		Width:            width,
		Height:           height,
		MinWidth:         520,
		MinHeight:        500,
		BackgroundColour: application.NewRGB(12, 15, 24),
		URL:              startURL,
		Windows: application.WindowsWindow{
			Theme: application.Dark,
		},
	})

	setup.Bind(app, window)
	window.Center()
	window.Show()
	window.Focus()

	if err := app.Run(); err != nil {
		log.Fatal(err)
	}
}
