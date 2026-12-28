; 安裝檔與移除程式裡 SoundFader 自己的步驟，由 Tauri 的 NSIS 範本在固定的時機執行。
;
; 只結束、刪除安裝資料夾內由安裝檔放進去的檔案；清單在 installed-files.txt，由 scripts/bundle.ts 產生。
; 使用者可能把程式裝在放了其他檔案的資料夾，所以不整個刪除 plugins。

!define SF_LIST "installed-files.txt"
!define SF_RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define SF_PROCESS_ACCESS 0x101001 ; SYNCHRONIZE | QUERY_LIMITED_INFORMATION | TERMINATE

Var SfAutostart
Var SfHandle
Var SfLine
Var SfPath
Var SfTry
Var SfIsFree

!macro SfFunctions un

; 結束從 $SfPath 執行的程式。逐一比對完整路徑，放在別處的同名程式不受影響。
Function ${un}SfStop
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  System::Alloc 16384
  Pop $1
  System::Call 'psapi::EnumProcesses(p r1, i 16384, *i .r2)'
  IntOp $2 $2 / 4
  StrCpy $3 0
  ${DoWhile} $3 < $2
    IntOp $4 $3 * 4
    IntOp $4 $1 + $4
    System::Call '*$4(i .r4)'
    System::Call 'kernel32::OpenProcess(i ${SF_PROCESS_ACCESS}, i 0, i r4) p .r5'
    ${If} $5 P<> 0
      StrCpy $6 ""
      System::Call 'kernel32::QueryFullProcessImageNameW(p r5, i 0, w .r6, *i ${NSIS_MAX_STRLEN}) i .r0'
      ${If} $0 <> 0
      ${AndIf} $6 == $SfPath
        System::Call 'kernel32::TerminateProcess(p r5, i 0)'
        System::Call 'kernel32::WaitForSingleObject(p r5, i 5000)'
      ${EndIf}
      System::Call 'kernel32::CloseHandle(p r5)'
    ${EndIf}
    IntOp $3 $3 + 1
  ${Loop}
  System::Free $1
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; 結束 $SfPath 並確認檔案能更換，結果在 $SfIsFree。防毒軟體可能暫時占用，AI 工具也可能馬上重新啟動它，所以要重試。
Function ${un}SfFree
  StrCpy $SfIsFree 1
  ${IfNot} ${FileExists} $SfPath
    Return
  ${EndIf}
  StrCpy $SfTry 0
  ${DoWhile} $SfTry < 10
    Call ${un}SfStop
    ClearErrors
    FileOpen $SfHandle $SfPath a
    ${IfNot} ${Errors}
      FileClose $SfHandle
      Return
    ${EndIf}
    IntOp $SfTry $SfTry + 1
    Sleep 300
  ${Loop}
  StrCpy $SfIsFree 0
FunctionEnd

; 從 $SfHandle 讀一行到 $SfLine，讀完時是空的。
Function ${un}SfReadLine
  Push $0
  ClearErrors
  FileRead $SfHandle $SfLine
  ${If} ${Errors}
    StrCpy $SfLine ""
  ${EndIf}
  ${Do}
    StrCpy $0 $SfLine 1 -1
    ${If} $0 != "$\r"
    ${AndIf} $0 != "$\n"
      ${ExitDo}
    ${EndIf}
    StrCpy $SfLine $SfLine -1
  ${Loop}
  Pop $0
FunctionEnd

; 還有檔案不能更換時整個停止；這時什麼都還沒改變，原本的版本仍可使用。
Function ${un}SfRequireFree
  Call ${un}SfFree
  ${If} $SfIsFree = 1
    Return
  ${EndIf}
  ${Select} $LANGUAGE
    ${Case} 1028
      StrCpy $SfLine "檔案正在使用中，沒有做任何變更。請關閉使用它的程式後再試一次。"
    ${Case} 2052
      StrCpy $SfLine "文件正在使用中，没有做任何更改。请关闭使用它的程序后再试一次。"
    ${Case} 1041
      StrCpy $SfLine "ファイルが使用中のため、何も変更していません。使用しているアプリを閉じてから、もう一度お試しください。"
    ${CaseElse}
      StrCpy $SfLine "A file is in use, so nothing was changed. Close the app that is using it and try again."
  ${EndSelect}
  MessageBox MB_OK|MB_ICONEXCLAMATION "$SfLine$\n$\n$SfPath" /SD IDOK
  Abort "$SfLine $SfPath"
FunctionEnd

; 主程式已經結束後，結束插件與 AI 工具啟動的連線程式。
Function ${un}SfStopAll
  Push $0
  StrCpy $SfPath "$INSTDIR\SoundFader.exe"
  Call ${un}SfRequireFree
  ClearErrors
  FileOpen $0 "$INSTDIR\${SF_LIST}" r
  ${IfNot} ${Errors}
    ${Do}
      StrCpy $SfHandle $0
      Call ${un}SfReadLine
      ${If} $SfLine == ""
        ${ExitDo}
      ${EndIf}
      StrCpy $SfPath $SfLine "" -4
      ${If} $SfPath == ".exe"
        StrCpy $SfPath "$INSTDIR\$SfLine"
        Call ${un}SfRequireFree
      ${EndIf}
    ${Loop}
    FileClose $0
  ${EndIf}
  Pop $0
FunctionEnd

!macroend

!insertmacro SfFunctions ""
!insertmacro SfFunctions "un."

; 刪除上一版放進來的檔案，新版沒有的才不會留下。
Function SfRemoveOld
  Push $0
  Push $1
  ClearErrors
  FileOpen $0 "$INSTDIR\${SF_LIST}" r
  ${IfNot} ${Errors}
    ${Do}
      StrCpy $SfHandle $0
      Call SfReadLine
      ${If} $SfLine == ""
        ${ExitDo}
      ${EndIf}
      Delete "$INSTDIR\$SfLine"
      ; 空了的資料夾一併刪除，裡面還有別的檔案時會留著
      ${GetParent} $SfLine $1
      ${DoWhile} $1 != ""
        RMDir "$INSTDIR\$1"
        ${GetParent} $1 $1
      ${Loop}
    ${Loop}
    FileClose $0
    Delete "$INSTDIR\${SF_LIST}"
  ${EndIf}
  Pop $1
  Pop $0
FunctionEnd

; 手動執行新版安裝檔時，可以選擇先移除舊版；移除會刪掉開機啟動，安裝完要恢復。
!define MUI_CUSTOMFUNCTION_GUIINIT SfRememberAutostart
Function SfRememberAutostart
  ReadRegStr $SfAutostart HKCU "${SF_RUN}" "SoundFader"
FunctionEnd

; 更新沒有完成時，重新開啟原本的版本。
Function .onInstFailed
  Push $0
  Push $1
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/R" $1
  ${IfNot} ${Errors}
  ${AndIf} ${FileExists} "$INSTDIR\SoundFader.exe"
    ${GetOptions} $0 "/ARGS" $1
    nsis_tauri_utils::RunAsUser "$INSTDIR\SoundFader.exe" "$1"
  ${EndIf}
  Pop $1
  Pop $0
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  ; 要先結束主程式，否則它會重新啟動插件
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  Call SfStopAll
  Call SfRemoveOld
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $SfAutostart != ""
    ReadRegStr $SfLine HKCU "${SF_RUN}" "SoundFader"
    ${If} $SfLine == ""
      WriteRegStr HKCU "${SF_RUN}" "SoundFader" '"$INSTDIR\${MAINBINARYNAME}.exe" --tray'
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  Call un.SfStopAll
  ReadRegStr $SfAutostart HKCU "${SF_RUN}" "SoundFader"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; 範本不看內容就刪掉開機啟動；指向別的位置時不是這個安裝的，要放回去
  ${If} $UpdateMode <> 1
  ${AndIf} $SfAutostart != ""
    StrCpy $SfPath '"$INSTDIR\${MAINBINARYNAME}.exe"'
    StrLen $SfLine $SfPath
    StrCpy $SfLine $SfAutostart $SfLine
    ${If} $SfLine != $SfPath
      WriteRegStr HKCU "${SF_RUN}" "SoundFader" $SfAutostart
    ${EndIf}
  ${EndIf}

  ; 範本的「刪除應用程式資料」只刪 WebView2 的資料，使用者的設定與版面放在另一個資料夾
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$APPDATA\SoundFader"
  ${EndIf}
!macroend
