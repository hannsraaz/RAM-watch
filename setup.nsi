Unicode true
!ifndef VERSION
  !define VERSION "1.1.0"
!endif
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
Name "RAMWatch"
OutFile "..\RAMWatch-Setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\RamWatch"
SetCompressor /SOLID lzma
BrandingText "RAMWatch ${VERSION}"
VIProductVersion ${VERSION}.0
VIAddVersionKey "ProductName" "RAMWatch"
VIAddVersionKey "FileDescription" "RAMWatch Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "RAMWatch"
!define MUI_ICON "ramwatch.ico"
!define MUI_UNICON "ramwatch.ico"
!define MUI_WELCOMEPAGE_TITLE "Install RAMWatch"
!define MUI_WELCOMEPAGE_TEXT "Monitor memory from the Windows system tray and automatically trim minimized apps when memory runs low.$\r$\n$\r$\nSetup installs RAMWatch for your account, adds it to Start and runs it in the background at sign-in. An existing copy will restart."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\RAMWatch.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open RAMWatch"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RAMWatch"
!macro CloseMonitor
 FindWindow $0 "RamWatchTray_819A2" "RAMWatch"
 ${If} $0 != 0
  SendMessage $0 32771 0 0 /TIMEOUT=2000
  Sleep 200
  FindWindow $0 "RamWatchTray_819A2" "RAMWatch"
  ${If} $0 != 0
   SendMessage $0 16 0 0 /TIMEOUT=2000
   Sleep 450
  ${EndIf}
 ${EndIf}
!macroend
Section
 ${IfNot} ${RunningX64}
  MessageBox MB_OK "RAMWatch requires 64-bit Windows." /SD IDOK
  Abort
 ${EndIf}
 SetShellVarContext current
 SetOutPath "$INSTDIR"
 !insertmacro CloseMonitor
 File "RAMWatch.exe"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$SMPROGRAMS\RAMWatch.lnk" "$INSTDIR\RAMWatch.exe"
 CreateShortcut "$SMSTARTUP\RAMWatch.lnk" "$INSTDIR\RAMWatch.exe" "--background"
 WriteRegStr HKCU "${KEY}" "DisplayName" "RAMWatch"
 WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
 WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\RAMWatch.exe"
 WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 WriteRegDWORD HKCU "${KEY}" "NoModify" 1
 WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
 IfSilent 0 +2
 Exec '"$INSTDIR\RAMWatch.exe" --background'
SectionEnd
Section "Uninstall"
 SetShellVarContext current
 !insertmacro CloseMonitor
 Delete "$SMSTARTUP\RAMWatch.lnk"
 Delete "$SMPROGRAMS\RAMWatch.lnk"
 Delete "$INSTDIR\RAMWatch.exe"
 Delete "$INSTDIR\Uninstall.exe"
 DeleteRegKey HKCU "${KEY}"
 RMDir "$INSTDIR"
SectionEnd
