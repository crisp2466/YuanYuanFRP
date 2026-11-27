; Custom NSIS hooks for the YuanYuanFRP installer.
;
; The Tauri template already creates the Start Menu entry on every install and
; the desktop shortcut on a fresh install (it deliberately skips the latter on
; updates so a user-removed shortcut is not resurrected). Only Windows Security
; exclusions are handled here.
;
; Note: exclusions require administrator rights. The default install mode is
; per-user and does not elevate, so this attempt normally fails; the failure is
; intentional and silent — the app works fine without it.

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "正在尝试添加 Windows 安全中心排除项..."
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "try { Add-MpPreference -ExclusionPath $\"$INSTDIR$\" -ErrorAction Stop } catch { }"'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "try { Remove-MpPreference -ExclusionPath $\"$INSTDIR$\" -ErrorAction SilentlyContinue } catch { }"'
  Pop $0

  ; The stock uninstaller already removes $APPDATA\${BUNDLEID} (cn.yuanyuan.frp)
  ; when "Delete app data" is checked — that is where config now lives.
  ; Older builds used YuanYuanFRP as the folder name; migration copies data to
  ; the new location without removing the source, so clean up any leftover
  ; legacy folders here as well.
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\YuanYuanFRP"
  ${EndIf}
!macroend
