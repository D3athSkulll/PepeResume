; Windows installer. Built with NSIS:  makensis packaging/windows.nsi
; Installs for the current user only, so it needs no administrator rights.
Unicode true
!include MUI2.nsh
!ifndef BIN
  !define BIN "..\target\release"
!endif
!ifndef OUT
  !define OUT "..\dist"
!endif
!define VERSION "1.0.0"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PepeResume"
Name "PepeResume"
OutFile "${OUT}\PepeResume-Setup-${VERSION}.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\PepeResume"
InstallDirRegKey HKCU "Software\PepeResume" "InstallDir"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "PepeResume"
VIAddVersionKey FileDescription "PepeResume setup"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey LegalCopyright ""
!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\pepe-resume.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open PepeResume"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "PepeResume" Main
  SectionIn RO
  SetOutPath "$INSTDIR"
  ClearErrors
  File "${BIN}\pepe-resume.exe"
  IfErrors 0 +3
    MessageBox MB_ICONEXCLAMATION "PepeResume is open. Close it and run the setup again." /SD IDOK
    Abort
  File "..\assets\icon.ico"
  File "..\CREDITS.md"
  CreateShortCut "$SMPROGRAMS\PepeResume.lnk" "$INSTDIR\pepe-resume.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; Tell Windows to read the icons again
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  WriteRegStr HKCU "Software\PepeResume" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "DisplayName" "PepeResume"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd
Section "Terminal version" Terminal
  SetOutPath "$INSTDIR"
  File "${BIN}\pepe-resume-tui.exe"
  CreateShortCut "$SMPROGRAMS\PepeResume (terminal).lnk" "$INSTDIR\pepe-resume-tui.exe" "" "$INSTDIR\icon.ico"
SectionEnd
Section "Desktop shortcut" Desktop
  CreateShortCut "$DESKTOP\PepeResume.lnk" "$INSTDIR\pepe-resume.exe"
SectionEnd
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${Main} "The program and its Start menu entry."
  !insertmacro MUI_DESCRIPTION_TEXT ${Terminal} "The same editor for keyboard use in a terminal."
  !insertmacro MUI_DESCRIPTION_TEXT ${Desktop} "An icon on the desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; Removes only what was installed. Resumes, backups and settings stay.
Section "Uninstall"
  Delete "$INSTDIR\pepe-resume.exe"
  Delete "$INSTDIR\pepe-resume-tui.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\CREDITS.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\PepeResume.lnk"
  Delete "$SMPROGRAMS\PepeResume (terminal).lnk"
  Delete "$DESKTOP\PepeResume.lnk"
  DeleteRegKey HKCU "${KEY}"
  DeleteRegKey HKCU "Software\PepeResume"
SectionEnd
