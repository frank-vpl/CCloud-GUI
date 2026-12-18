Unicode True
!define VERSION "2.2.0"
!include MUI2.nsh
!include x64.nsh
!ifndef STAGE
!define STAGE "..\stage\windows"
!endif
!ifndef OUTFILE
!define OUTFILE "..\dist\CCloud-windows-setup.exe"
!endif
Name "CCloud"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\CCloud"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 32
Icon "../assets/CCloud.ico"
UninstallIcon "../assets/CCloud.ico"
BrandingText "CCloud by Hossein Pira"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "CCloud"
VIAddVersionKey /LANG=1033 "CompanyName" "Hossein Pira"
VIAddVersionKey /LANG=1033 "FileDescription" "CCloud Setup by Hossein Pira"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Copyright Hossein Pira"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\CCloud.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Farsi"
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "CCloud requires 64-bit Windows."
    Abort
  ${EndIf}
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd
Section
  SetOutPath "$INSTDIR"
  File "${STAGE}/CCloud.exe"
  File "${STAGE}/libmpv-2.dll"
  File /nonfatal "${STAGE}/vulkan-1.dll"
  File "${STAGE}/LICENSE.txt"
  File "${STAGE}/THIRD-PARTY.txt"
  File "${STAGE}/Vazirmatn-OFL.txt"
  File "${STAGE}/GPL-2.txt"
  File "${STAGE}/LGPL-2.1.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\CCloud.lnk" "$INSTDIR\CCloud.exe"
  CreateShortcut "$DESKTOP\CCloud.lnk" "$INSTDIR\CCloud.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CCloud" "DisplayName" "CCloud"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CCloud" "Publisher" "Hossein Pira"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CCloud" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CCloud" "DisplayIcon" "$INSTDIR\CCloud.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CCloud" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
  Delete "$DESKTOP\CCloud.lnk"
  Delete "$SMPROGRAMS\CCloud.lnk"
  Delete "$INSTDIR\CCloud.exe"
  Delete "$INSTDIR\libmpv-2.dll"
  Delete "$INSTDIR\vulkan-1.dll"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY.txt"
  Delete "$INSTDIR\Vazirmatn-OFL.txt"
  Delete "$INSTDIR\GPL-2.txt"
  Delete "$INSTDIR\LGPL-2.1.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CCloud"
SectionEnd
