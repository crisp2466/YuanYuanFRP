; Custom NSIS hooks for the YuanYuanFRP installer.
;
; The Tauri template already creates the Start Menu entry on every install and
; the desktop shortcut on a fresh install (it deliberately skips the latter on
; updates so a user-removed shortcut is not resurrected).
;
; This file adds a branded first page and handles the Windows Security
; exclusions. The installer itself stays per-user and never elevates; the
; exclusion helper re-launches itself through UAC for that single step, so
; declining the prompt is harmless. Silent, passive and update runs never
; prompt.

; Assets used by this file. Resolved here because ${__FILEDIR__} inside a
; macro body expands to the file that inserts the macro, not this one.
!define YY_INSTALLER_DIR "${__FILEDIR__}\installer"

; ---------------------------------------------------------------------------
; Branded first page (replaces the stock MUI welcome page)
; ---------------------------------------------------------------------------

!macroundef MUI_PAGE_WELCOME

!macro MUI_PAGE_WELCOME
  !verbose push
  !verbose ${MUI_VERBOSE}

  !insertmacro MUI_PAGE_INIT
  !undef /noerrors MUI_PAGE_CUSTOMFUNCTION_PRE
  !insertmacro MUI_PAGE_FUNCTION_FULLWINDOW

  Page custom YYWelcomePageShow

  !verbose pop
!macroend

Var YYWelcomePage
Var YYWelcomeImage
Var YYWelcomeBitmap

Function YYWelcomePageShow
  ; Never show wizard pages in unattended runs.
  ${If} ${Silent}
    Abort
  ${EndIf}
  ${GetOptions} $CMDLINE "/P" $R9
  ${IfNot} ${Errors}
    Abort
  ${EndIf}

  InitPluginsDir

  ; Keep the artwork in sync with the language MUI is using (1033 = English).
  ${If} $LANGUAGE = 1033
    File /oname=$PLUGINSDIR\yy-welcome.bmp "${YY_INSTALLER_DIR}\welcome-en.bmp"
  ${Else}
    File /oname=$PLUGINSDIR\yy-welcome.bmp "${YY_INSTALLER_DIR}\welcome-zh.bmp"
  ${EndIf}

  nsDialogs::Create 1044
  Pop $YYWelcomePage
  ${If} $YYWelcomePage == error
    Abort
  ${EndIf}
  SetCtlColors $YYWelcomePage 0xF5EBE6 0x160F0C

  ${NSD_CreateBitmap} 0 0 100% 100% ""
  Pop $YYWelcomeImage
  ${If} $YYWelcomeImage != error
    ${NSD_SetStretchedImage} $YYWelcomeImage "$PLUGINSDIR\yy-welcome.bmp" $YYWelcomeBitmap
    SetCtlColors $YYWelcomeImage 0xF5EBE6 0x160F0C
  ${EndIf}

  Call muiPageLoadFullWindow
  nsDialogs::Show
  Call muiPageUnloadFullWindow

  ${NSD_FreeImage} $YYWelcomeBitmap
FunctionEnd

; ---------------------------------------------------------------------------
; Windows Security exclusions
; ---------------------------------------------------------------------------

!macro NSIS_HOOK_POSTINSTALL
  ${IfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
  ${AndIf} $UpdateMode <> 1
    InitPluginsDir
    File /oname=$PLUGINSDIR\yyfrp-defender.ps1 "${YY_INSTALLER_DIR}\defender.ps1"
    DetailPrint "正在请求管理员权限，以将安装目录添加到 Windows 安全中心排除项..."
    ; Sysnative addresses 64-bit PowerShell from the 32-bit installer stub;
    ; the Defender module is only available there.
    nsExec::ExecToStack '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\yyfrp-defender.ps1" -Mode Add -TargetPath "$INSTDIR"'
    Pop $0
    Pop $1
    ${If} $0 == 0
      DetailPrint "已添加 Windows 安全中心排除项。"
    ${Else}
      DetailPrint "未添加 Windows 安全中心排除项（已取消授权或当前环境不支持），不影响使用。"
    ${EndIf}
    Delete "$PLUGINSDIR\yyfrp-defender.ps1"
  ${EndIf}
!macroend

!macro YY_REMOVE_FRPC DIRECTORY
  StrCpy $0 "${DIRECTORY}"
  System::Call 'kernel32::GetFileAttributesW(w r0) i.r1'
  ${If} $1 <> -1
    ; Preserve junctions and directory symlinks that belong to the user.
    IntOp $1 $1 & 0x400
    ${If} $1 = 0
      ${If} ${FileExists} "$0\frpc.exe"
        ClearErrors
        Delete "$0\frpc.exe"
        ${If} ${Errors}
          DetailPrint "无法删除托管的 frpc 文件 $0\frpc.exe。"
          SetErrorLevel 2
        ${Else}
          RMDir "$0"
        ${EndIf}
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${IfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
  ${AndIf} $UpdateMode <> 1
    InitPluginsDir
    File /oname=$PLUGINSDIR\yyfrp-defender.ps1 "${YY_INSTALLER_DIR}\defender.ps1"
    DetailPrint "正在请求管理员权限，以移除 Windows 安全中心排除项..."
    nsExec::ExecToStack '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\yyfrp-defender.ps1" -Mode Remove -TargetPath "$INSTDIR"'
    Pop $0
    Pop $1
    Delete "$PLUGINSDIR\yyfrp-defender.ps1"
  ${EndIf}

  ; Keep unrelated files in custom installation directories.
  ${If} $UpdateMode <> 1
    !insertmacro YY_REMOVE_FRPC "$INSTDIR\bin"
    !insertmacro YY_REMOVE_FRPC "$INSTDIR\frpc"
    RMDir "$INSTDIR"
  ${EndIf}

  ; The stock uninstaller already removes $APPDATA\${BUNDLEID} (cn.yuanyuan.frp)
  ; and $LOCALAPPDATA\${BUNDLEID} when "Delete app data" is checked. Older
  ; builds used YuanYuanFRP as the folder name; migration copies data to the
  ; new location without removing the source, so clean up any leftover legacy
  ; folders here as well.
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\YuanYuanFRP"
    ${If} ${FileExists} "$APPDATA\YuanYuanFRP\*.*"
    ${OrIf} ${FileExists} "$APPDATA\${BUNDLEID}\*.*"
    ${OrIf} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\*.*"
      DetailPrint "部分 YuanYuanFRP 应用数据未能删除。"
      SetErrorLevel 2
    ${EndIf}
  ${EndIf}
!macroend
