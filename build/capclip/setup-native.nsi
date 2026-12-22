Unicode true
!include "MUI2.nsh"
!define APP "CapClip"
!define VERSION "2.0.0"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\CapClip"
Name "${APP}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\CapClip"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 32
Icon "${ICON}"
UninstallIcon "${ICON}"
VIProductVersion "2.0.0.0"
VIAddVersionKey "ProductName" "CapClip"
VIAddVersionKey "FileDescription" "CapClip standalone installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright Filee contributors and MO3"
!define MUI_ABORTWARNING
!define MUI_WELCOMEFINISHPAGE_BITMAP "${WELCOME}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\CapClip.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open CapClip"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install"
  SetShellVarContext current
  ; Remove a registered previous build using its own uninstaller before replacement.
  ReadRegStr $0 HKCU "${UNINSTALL}" "InstallLocation"
  StrCmp $0 "$INSTDIR" 0 install_files
  IfFileExists "$INSTDIR\Uninstall.exe" 0 install_files
  nsExec::ExecToStack 'tasklist.exe /FI "IMAGENAME eq CapClip.exe" /NH /FO CSV'
  Pop $1
  Pop $2
  StrCpy $2 $2 13
  StrCmp $2 '"CapClip.exe"' running_app
  InitPluginsDir
  CopyFiles /SILENT "$INSTDIR\Uninstall.exe" "$PLUGINSDIR"
  ExecWait '"$PLUGINSDIR\Uninstall.exe" /S _?=$INSTDIR' $1
  Delete "$PLUGINSDIR\Uninstall.exe"
  StrCmp $1 0 install_files
running_app:
  Abort "Close CapClip and run the installer again."
install_files:
  SetOutPath "$INSTDIR"
  File /r "${STAGE}\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\CapClip.lnk" "$INSTDIR\CapClip.exe"
  CreateDirectory "$SMPROGRAMS\CapClip"
  CreateShortcut "$SMPROGRAMS\CapClip\CapClip.lnk" "$INSTDIR\CapClip.exe"
  CreateShortcut "$SMPROGRAMS\CapClip\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "CapClip"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "MO3"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\CapClip.exe"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$DESKTOP\CapClip.lnk"
  Delete "$SMPROGRAMS\CapClip\CapClip.lnk"
  Delete "$SMPROGRAMS\CapClip\Uninstall.lnk"
  RMDir "$SMPROGRAMS\CapClip"
  DeleteRegKey HKCU "${UNINSTALL}"
  !include "${UNINSTALL_FILES}"
  Delete /REBOOTOK "$INSTDIR\Uninstall.exe"
  RMDir /REBOOTOK "$INSTDIR"
SectionEnd
