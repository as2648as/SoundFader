; scripts/check-installer.ts 編譯的小型安裝檔：以真正的 app/installer/hooks.nsh 更換假的檔案。
; 步驟的順序和 Tauri 的範本相同，但不寫登錄檔，也不建立捷徑。

Unicode true
RequestExecutionLevel user
SilentInstall silent
SilentUnInstall silent
SetCompress off
Name "SoundFader check"
OutFile "${OUTFILE}"
InstallDir "${FOLDER}"
!addplugindir "${PLUGINS}"

!define PRODUCTNAME "SoundFader"
!define MAINBINARYNAME "SoundFader"

!include LogicLib.nsh
!include FileFunc.nsh

; 範本用它詢問是否關閉主程式；這裡沒有主程式在執行
!macro CheckIfAppIsRunning executablePath productName
!macroend

!include "${HOOKS}"

; 原本的位置是使用者真正的開機啟動，換成不存在的位置
!define /redef SF_RUN "Software\SoundFader\check-installer"

Section Install
  SetOutPath $INSTDIR
  !insertmacro NSIS_HOOK_PREINSTALL
  File /nonfatal /r "${FILES}\*"
  !ifdef STOP
    Abort
  !endif
  WriteUninstaller "$INSTDIR\uninstall.exe"
  !insertmacro NSIS_HOOK_POSTINSTALL
SectionEnd

Section Uninstall
  !insertmacro NSIS_HOOK_PREUNINSTALL
  !include "${REMOVE}"
SectionEnd
