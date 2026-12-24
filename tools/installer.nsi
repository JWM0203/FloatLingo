Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
AllowSkipFiles off
Name "浮译 FloatLingo"
OutFile "${OUTFILE}"
!define HOME "$LOCALAPPDATA\Programs\FloatLingo"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\FloatLingo"
!define LINK "浮译 FloatLingo.lnk"
InstallDir "${HOME}"
BrandingText "FloatLingo  ${VERSION}"

!include "MUI2.nsh"
!include "x64.nsh"
!include "Win\COM.nsh"
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "FloatLingo"
VIAddVersionKey "CompanyName" "JWM0203"
VIAddVersionKey "FileDescription" "FloatLingo Setup (Windows x64)"
VIAddVersionKey "LegalCopyright" "Copyright (c) JWM0203"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}.0"

!define MUI_COMPONENTSPAGE_NODESC
!define MUI_COMPONENTSPAGE_TEXT_TOP "$(InstallInfo)"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\FloatLingo.exe"
!define MUI_FINISHPAGE_TEXT "$(Complete)"
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "$(RemoveInfo)"
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

LangString InstallInfo ${LANG_SIMPCHINESE} "仅为当前用户安装。安装版与便携版共用设置，升级前请先退出浮译。$\r$\n$\r$\n位置：$INSTDIR"
LangString InstallInfo ${LANG_ENGLISH} "Install for the current user. Settings are shared with the portable version. Quit FloatLingo before upgrading.$\r$\n$\r$\n$INSTDIR"
LangString MainFiles ${LANG_SIMPCHINESE} "浮译 ${VERSION} 和开始菜单快捷方式"
LangString MainFiles ${LANG_ENGLISH} "FloatLingo ${VERSION} and Start menu shortcut"
LangString DesktopLink ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString DesktopLink ${LANG_ENGLISH} "Create a desktop shortcut"
LangString Complete ${LANG_SIMPCHINESE} "安装完成。启动后，屏幕右侧会出现一个圆钮。$\r$\n$\r$\n在网页或文档中选中文字，点「翻译」查看译文。右键圆钮或任务栏托盘图标可打开设置或退出。"
LangString Complete ${LANG_ENGLISH} "FloatLingo is installed. Select some text and click 翻译. Right-click the floating button or tray icon for settings or to quit. The application uses Simplified Chinese."
LangString RemoveInfo ${LANG_SIMPCHINESE} "将移除浮译和安装时创建的快捷方式。你的设置、密钥和离线模型会保留在当前用户目录。"
LangString RemoveInfo ${LANG_ENGLISH} "Remove FloatLingo and its shortcuts. Your profile, saved credentials and offline models will be kept."
LangString QuitFirst ${LANG_SIMPCHINESE} "浮译正在运行。请右键浮译圆钮或托盘图标，选择「退出浮译」，然后重试。"
LangString QuitFirst ${LANG_ENGLISH} "Right-click the FloatLingo button or tray icon and choose 退出浮译 to quit, then retry."
LangString Need64 ${LANG_SIMPCHINESE} "浮译需要 64 位 Windows。"
LangString Need64 ${LANG_ENGLISH} "FloatLingo requires 64-bit Windows."
LangString Conflict ${LANG_SIMPCHINESE} "安装位置已有其他文件或安装记录不匹配，请检查后再试。$\r$\n$INSTDIR"
LangString Conflict ${LANG_ENGLISH} "Check the existing files or installation record for this location before continuing.$\r$\n$INSTDIR"

!include "FileFunc.nsh"
Var Destination
Var Registration
Var MenuPath
Var DesktopPath
Var Smoke

; Use the same binary for package tests. Silent /SMOKE has a fixed test
; destination and never targets the user's program, shell or uninstall key.
!macro SetPaths
  SetShellVarContext current
  SetRegView 64
  StrCpy $Smoke 0
  StrCpy $Destination "${HOME}"
  StrCpy $Registration "${APPKEY}"
  StrCpy $MenuPath "$SMPROGRAMS\${LINK}"
  StrCpy $DesktopPath "$DESKTOP\${LINK}"
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/SMOKE" $1
  ${IfNot} ${Errors}
    IfSilent +2
    Abort
    StrCpy $Smoke 1
    StrCpy $Destination "$TEMP\FloatLingo 安装测试\app"
    StrCpy $Registration "Software\FloatLingo.InstallerTest"
    StrCpy $MenuPath "$TEMP\FloatLingo 安装测试\Start.lnk"
    StrCpy $DesktopPath "$TEMP\FloatLingo 安装测试\Desktop.lnk"
  ${EndIf}
  ClearErrors
!macroend

!macro CheckIdle
  StrCmp $Smoke 1 idle
  check:
    System::Call 'kernel32::OpenEventW(i 0x100000, i 0, w "Local\FloatLingo.Open.v1") p.r0'
    StrCmp $0 0 idle
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(QuitFirst)" /SD IDCANCEL IDRETRY check
    SetErrorLevel 2
    Abort
  idle:
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "$(Need64)" /SD IDOK
    SetErrorLevel 3
    Abort
  ${EndIf}
  !insertmacro SetPaths
  StrCpy $INSTDIR "$Destination"
FunctionEnd

Section "$(MainFiles)" Main
  SectionIn RO
  !insertmacro CheckIdle
  ; Do not overwrite a portable copy placed here by hand.
  ReadRegStr $0 HKCU "$Registration" "InstallLocation"
  StrCmp $0 "$INSTDIR" install
  StrCmp $0 "" 0 conflict
  IfFileExists "$INSTDIR\FloatLingo.exe" conflict
  IfFileExists "$INSTDIR\Uninstall.exe" conflict
  IfFileExists "$INSTDIR\LICENSE" conflict
  IfFileExists "$INSTDIR\START_HERE.txt" conflict
  IfFileExists "$INSTDIR\THIRD-PARTY-NOTICES.txt" conflict
  IfFileExists "$INSTDIR\tools\install_offline.py" conflict install
  conflict:
    MessageBox MB_OK|MB_ICONSTOP "$(Conflict)" /SD IDOK
    SetErrorLevel 4
    Abort
  install:
    SetOutPath "$INSTDIR"
    File "${STAGE}\FloatLingo.exe"
    File "${STAGE}\LICENSE"
    File "${STAGE}\START_HERE.txt"
    File "${STAGE}\THIRD-PARTY-NOTICES.txt"
    SetOutPath "$INSTDIR\tools"
    File "${STAGE}\tools\install_offline.py"
    SetOutPath "$INSTDIR"
    ClearErrors
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    WriteRegStr HKCU "$Registration" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "$Registration" "DisplayName" "浮译 FloatLingo"
    WriteRegStr HKCU "$Registration" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "$Registration" "Publisher" "JWM0203"
    WriteRegStr HKCU "$Registration" "URLInfoAbout" "https://github.com/JWM0203/FloatLingo"
    WriteRegStr HKCU "$Registration" "DisplayIcon" "$INSTDIR\FloatLingo.exe"
    WriteRegStr HKCU "$Registration" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "$Registration" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "$Registration" "NoModify" 1
    WriteRegDWORD HKCU "$Registration" "NoRepair" 1
    IfErrors failed
    IfFileExists "$MenuPath" done
    CreateShortcut "$MenuPath" "$INSTDIR\FloatLingo.exe"
    IfErrors failed done
  failed:
    SetErrorLevel 5
    Abort
  done:
SectionEnd

Section "$(DesktopLink)" Desktop
  IfFileExists "$DesktopPath" done
  ClearErrors
  CreateShortcut "$DesktopPath" "$INSTDIR\FloatLingo.exe"
  IfErrors 0 done
    SetErrorLevel 5
    Abort
  done:
SectionEnd

; Only remove shortcuts that still point to the installed application.
Function un.RemoveLink
  Pop $5
  IfFileExists "$5" 0 done
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '(r5,0).r2'
      ${If} $2 = 0
        ${IShellLink::GetPath} $0 '(.r3,${NSIS_MAX_STRLEN},0,0).r2'
        ${If} $2 = 0
        ${AndIf} $3 == "$INSTDIR\FloatLingo.exe"
          Delete "$5"
        ${EndIf}
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
  done:
FunctionEnd

Section "Uninstall"
  !insertmacro SetPaths
  ReadRegStr $0 HKCU "$Registration" "InstallLocation"
  ${If} $INSTDIR != "$Destination"
  ${OrIf} $0 != "$INSTDIR"
    MessageBox MB_OK|MB_ICONSTOP "$(Conflict)" /SD IDOK
    SetErrorLevel 4
    Abort
  ${EndIf}
  !insertmacro CheckIdle
  Delete "$INSTDIR\FloatLingo.exe"
  IfFileExists "$INSTDIR\FloatLingo.exe" 0 removed
  SetErrorLevel 5
  Abort
  removed:
  Push "$MenuPath"
  Call un.RemoveLink
  Push "$DesktopPath"
  Call un.RemoveLink
  Delete "$INSTDIR\tools\install_offline.py"
  RMDir "$INSTDIR\tools"
  Delete "$INSTDIR\START_HERE.txt"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\LICENSE"
  DeleteRegKey HKCU "$Registration"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
