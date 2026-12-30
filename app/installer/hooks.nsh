; 安裝檔與移除程式裡 SoundFader 自己的步驟，由 Tauri 的 NSIS 範本在固定的時機執行。
;
; 只結束、刪除安裝資料夾內由安裝檔放進去的檔案；清單在 installed-files.txt，由 scripts/bundle.ts 產生。
; 新檔直接覆蓋舊檔，都寫好後才刪除新版沒有的檔案，中途失敗時才不會連原本的檔案都沒有。
; 使用者可能把程式裝在放了其他檔案的資料夾，所以不整個刪除 plugins。

!define SF_LIST "installed-files.txt"
!define SF_OLD_LIST "installed-files.old.txt" ; 安裝途中與中途失敗後才有，之前各版的清單都在裡面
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

; 從 $SfHandle 讀下一個有內容的行到 $SfLine，讀完時是空的。
Function ${un}SfReadLine
  Push $0
  ${Do}
    ClearErrors
    FileRead $SfHandle $SfLine
    ${If} ${Errors}
      StrCpy $SfLine ""
      ${ExitDo}
    ${EndIf}
    ${Do}
      StrCpy $0 $SfLine 1 -1
      ${If} $0 != "$\r"
      ${AndIf} $0 != "$\n"
        ${ExitDo}
      ${EndIf}
      StrCpy $SfLine $SfLine -1
    ${Loop}
  ${LoopUntil} $SfLine != ""
  Pop $0
FunctionEnd

; $SfPath 不能更換或寫入時整個停止。只能在更換或刪除檔案之前使用，這時原本的檔案都還在。
Function ${un}SfFail
  ${Select} $LANGUAGE
    ${Case} 1028
      StrCpy $SfLine "無法更換檔案，沒有做任何變更。請關閉使用它的程式，並確認磁碟空間足夠後再試一次。"
    ${Case} 2052
      StrCpy $SfLine "无法更换文件，没有做任何更改。请关闭使用它的程序，并确认磁盘空间足够后再试一次。"
    ${Case} 1041
      StrCpy $SfLine "ファイルを置き換えられないため、何も変更していません。使用しているアプリを閉じ、ディスクの空き容量を確認してから、もう一度お試しください。"
    ${CaseElse}
      StrCpy $SfLine "A file cannot be replaced, so nothing was changed. Close the app that is using it, make sure there is enough disk space, and try again."
  ${EndSelect}
  MessageBox MB_OK|MB_ICONEXCLAMATION "$SfLine$\n$\n$SfPath" /SD IDOK
  Abort "$SfLine $SfPath"
FunctionEnd

Function ${un}SfRequireFree
  Call ${un}SfFree
  ${If} $SfIsFree = 0
    Call ${un}SfFail
  ${EndIf}
FunctionEnd

; 結束 $SfPath 這份清單裡的程式。清單本身也要能更換，否則不知道有哪些檔案。
Function ${un}SfStopListed
  Push $0
  Call ${un}SfRequireFree
  ClearErrors
  FileOpen $0 $SfPath r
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

; 主程式已經結束後，結束插件與 AI 工具啟動的連線程式。
Function ${un}SfStopAll
  StrCpy $SfPath "$INSTDIR\SoundFader.exe"
  Call ${un}SfRequireFree
  StrCpy $SfPath "$INSTDIR\${SF_LIST}"
  Call ${un}SfStopListed
  StrCpy $SfPath "$INSTDIR\${SF_OLD_LIST}"
  Call ${un}SfStopListed
FunctionEnd

; 刪除 $SfLine 上層已經空了的資料夾，裡面還有別的檔案時會留著。
Function ${un}SfRemoveEmpty
  Push $0
  ${GetParent} $SfLine $0
  ${DoWhile} $0 != ""
    RMDir "$INSTDIR\$0"
    ${GetParent} $0 $0
  ${Loop}
  Pop $0
FunctionEnd

!macroend

!insertmacro SfFunctions ""
!insertmacro SfFunctions "un."

; 新檔會蓋掉原本的清單，先把內容加到 SF_OLD_LIST。上次安裝中途失敗時它還在，所以用附加的。
Function SfKeepList
  Push $0
  Push $1
  ${If} ${FileExists} "$INSTDIR\${SF_LIST}"
    StrCpy $SfPath "$INSTDIR\${SF_OLD_LIST}"
    ClearErrors
    FileOpen $0 "$INSTDIR\${SF_LIST}" r
    FileOpen $1 $SfPath a
    FileSeek $1 0 END
    ; 上次可能只寫到一半，最後一行沒有換行
    FileWrite $1 "$\r$\n"
    ${If} ${Errors}
      Call SfFail
    ${EndIf}
    ${Do}
      StrCpy $SfHandle $0
      Call SfReadLine
      ${If} $SfLine == ""
        ${ExitDo}
      ${EndIf}
      ClearErrors
      FileWrite $1 "$SfLine$\r$\n"
      ${If} ${Errors}
        Call SfFail
      ${EndIf}
    ${Loop}
    FileClose $1
    FileClose $0
  ${EndIf}
  Pop $1
  Pop $0
FunctionEnd

; 新檔都寫好後，刪除 SF_OLD_LIST 裡有、新的清單沒有的檔案。
; 新的清單讀不到或有檔案刪不掉時留著 SF_OLD_LIST，下次安裝再清。
Function SfRemoveUnlisted
  Push $0
  Push $1
  Push $2
  Push $3
  ClearErrors
  FileOpen $0 "$INSTDIR\${SF_OLD_LIST}" r
  FileOpen $1 "$INSTDIR\${SF_LIST}" r
  ${IfNot} ${Errors}
    StrCpy $3 1
    ${Do}
      StrCpy $SfHandle $0
      Call SfReadLine
      StrCpy $2 $SfLine
      ${If} $2 == ""
        ${ExitDo}
      ${EndIf}
      FileSeek $1 0
      StrCpy $SfHandle $1
      ${Do}
        Call SfReadLine
        ${If} $SfLine == ""
        ${OrIf} $SfLine == $2
          ${ExitDo}
        ${EndIf}
      ${Loop}
      ${If} $SfLine == ""
        StrCpy $SfLine $2
        ClearErrors
        Delete "$INSTDIR\$SfLine"
        ${If} ${Errors}
          StrCpy $3 0
        ${EndIf}
        Call SfRemoveEmpty
      ${EndIf}
    ${Loop}
    FileClose $1
    FileClose $0
    ${If} $3 = 1
      Delete "$INSTDIR\${SF_OLD_LIST}"
    ${EndIf}
  ${EndIf}
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

; 刪除 $SfPath 這份清單與它列出的檔案。
Function un.SfRemoveListed
  Push $0
  ClearErrors
  FileOpen $0 $SfPath r
  ${IfNot} ${Errors}
    ${Do}
      StrCpy $SfHandle $0
      Call un.SfReadLine
      ${If} $SfLine == ""
        ${ExitDo}
      ${EndIf}
      Delete "$INSTDIR\$SfLine"
      Call un.SfRemoveEmpty
    ${Loop}
    FileClose $0
    Delete $SfPath
  ${EndIf}
  Pop $0
FunctionEnd

; 手動執行新版安裝檔時，可以選擇先移除舊版；移除會刪掉開機啟動，安裝完要恢復。
!define MUI_CUSTOMFUNCTION_GUIINIT SfRememberAutostart
Function SfRememberAutostart
  ReadRegStr $SfAutostart HKCU "${SF_RUN}" "SoundFader"
FunctionEnd

; 決定要寫入的開機啟動，放在 $SfLine，空的是不更改。呼叫時 $SfLine 是目前的內容，
; $SfAutostart 是移除舊版之前的內容。
Function SfNextAutostart
  ${If} $SfLine == ""
  ${AndIf} $SfAutostart != ""
  ; 0.1.0 寫入的帶著 --tray，不換掉的話開機後會一直隱藏，不受設定影響
  ${OrIf} $SfLine == '"$INSTDIR\SoundFader.exe" --tray'
    StrCpy $SfLine '"$INSTDIR\SoundFader.exe"'
  ${Else}
    StrCpy $SfLine ""
  ${EndIf}
FunctionEnd

; 更新沒有完成時，重新開啟 SoundFader；主程式還沒更換時就是原本的版本。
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
  Call SfKeepList
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Call SfRemoveUnlisted
  ReadRegStr $SfLine HKCU "${SF_RUN}" "SoundFader"
  Call SfNextAutostart
  ${If} $SfLine != ""
    WriteRegStr HKCU "${SF_RUN}" "SoundFader" $SfLine
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  Call un.SfStopAll
  ; 範本只刪除自己這一版的檔案；安裝曾經中途失敗時，還有其他版的
  StrCpy $SfPath "$INSTDIR\${SF_LIST}"
  Call un.SfRemoveListed
  StrCpy $SfPath "$INSTDIR\${SF_OLD_LIST}"
  Call un.SfRemoveListed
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
