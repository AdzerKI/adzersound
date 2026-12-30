Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include x64.nsh
!include FileFunc.nsh

!define NAME AdzerSound
!define SITE https://github.com/AdzerKI/adzersound
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define EXE "$INSTDIR\${NAME}.exe"
!define MENU "$SMPROGRAMS\${NAME}.lnk"
!define DESKTOP "$DESKTOP\${NAME}.lnk"
!define FIREWALL "$SYSDIR\netsh.exe advfirewall firewall"
!define SYNCHRONIZE 0x100000
!define PATIENCE 5000

Name ${NAME}
OutFile "${OUTPUT}"
InstallDir "$PROGRAMFILES64\${NAME}"
BrandingText "${NAME} ${VERSION}"

VIProductVersion ${VERSION}.0
VIAddVersionKey ProductName ${NAME}
VIAddVersionKey FileDescription "${NAME} Setup"
VIAddVersionKey FileVersion ${VERSION}
VIAddVersionKey ProductVersion ${VERSION}
VIAddVersionKey LegalCopyright "MIT License"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDE}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TEXT $(welcome)
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TEXT $(finish)
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT $(desktop)
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION shortcut
!define MUI_FINISHPAGE_LINK $(donate)
!define MUI_FINISHPAGE_LINK_LOCATION https://vb-cable.com
!define MUI_PAGE_CUSTOMFUNCTION_SHOW offer
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE English
!insertmacro MUI_LANGUAGE Russian

LangString welcome ${LANG_ENGLISH} "${NAME} plays the sound of this computer on a network receiver.$\r$\n$\r$\nIt needs VB-CABLE, a virtual sound device by VB-Audio (vb-cable.com). If the computer doesn't have it, Setup will install it too.$\r$\n$\r$\nVB-CABLE is donationware: if you find it useful, pay the author what you think is right."
LangString welcome ${LANG_RUSSIAN} "${NAME} выводит звук этого компьютера на сетевой ресивер.$\r$\n$\r$\nДля работы нужно виртуальное звуковое устройство VB-CABLE компании VB-Audio (vb-cable.com). Если на компьютере его нет, оно установится вместе с программой.$\r$\n$\r$\nVB-CABLE распространяется как donationware: если программа вам пригодилась, заплатите автору, сколько считаете нужным."
LangString finish ${LANG_ENGLISH} "${NAME} is running. Click the sound wave icon next to the Windows clock and choose the receiver.$\r$\n$\r$\nIf you don't see the icon, look behind the arrow."
LangString finish ${LANG_RUSSIAN} "Программа ${NAME} запущена. Нажмите на значок со звуковой волной у часов Windows и выберите ресивер.$\r$\n$\r$\nЕсли значка не видно, он за стрелкой."
LangString desktop ${LANG_ENGLISH} "Create a desktop shortcut"
LangString desktop ${LANG_RUSSIAN} "Создать ярлык на рабочем столе"
LangString donate ${LANG_ENGLISH} "Support the author of VB-CABLE"
LangString donate ${LANG_RUSSIAN} "Поддержать автора VB-CABLE"
LangString unfit ${LANG_ENGLISH} "${NAME} needs 64-bit Windows 10 or later."
LangString unfit ${LANG_RUSSIAN} "Для ${NAME} нужна 64-разрядная Windows 10 или новее."
LangString busy ${LANG_ENGLISH} "${NAME} is running and doesn't close. Exit it and run Setup again."
LangString busy ${LANG_RUSSIAN} "Программа ${NAME} запущена и не закрывается. Выйдите из неё и запустите установку снова."
LangString sound ${LANG_ENGLISH} "Setting up the sound devices"
LangString sound ${LANG_RUSSIAN} "Настройка звуковых устройств"
LangString failed ${LANG_ENGLISH} "The sound devices were not set up:"
LangString failed ${LANG_RUSSIAN} "Не удалось настроить звуковые устройства:"

Var updated

!macro quit
  FindWindow $0 ${NAME}
  ${If} $0 <> 0
    System::Call 'user32::GetWindowThreadProcessId(p r0, *i .r1)'
    System::Call 'kernel32::OpenProcess(i ${SYNCHRONIZE}, i 0, i r1) p .r1'
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=${PATIENCE}
    System::Call 'kernel32::WaitForSingleObject(p r1, i ${PATIENCE})'
    System::Call 'kernel32::CloseHandle(p r1)'
  ${EndIf}
  nsExec::Exec '"$SYSDIR\taskkill.exe" /f /im ${NAME}.exe'
  Pop $0
!macroend

!macro free
  StrCpy $1 0
  ${Do}
    ClearErrors
    Delete "${EXE}"
    ${IfNot} ${Errors}
      ${Break}
    ${EndIf}
    IntOp $1 $1 + 1
    ${If} $1 > 75
      MessageBox MB_ICONSTOP $(busy) /SD IDOK
      Abort
    ${EndIf}
    Sleep 200
  ${Loop}
!macroend

!macro close
  nsExec::Exec '${FIREWALL} delete rule name=all dir=in program="${EXE}"'
  Pop $0
!macroend

Function .onInit
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    MessageBox MB_ICONSTOP $(unfit) /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Section
  ${If} ${FileExists} "${EXE}"
    StrCpy $updated 1
  ${EndIf}
  !insertmacro quit
  !insertmacro free
  SetOutPath $INSTDIR
  File "/oname=${NAME}.exe" "${PROGRAM}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "${MENU}" "${EXE}"

  WriteRegStr HKLM "${ENTRY}" DisplayName ${NAME}
  WriteRegStr HKLM "${ENTRY}" DisplayVersion ${VERSION}
  WriteRegStr HKLM "${ENTRY}" DisplayIcon "${EXE}"
  WriteRegStr HKLM "${ENTRY}" Publisher "Konstantin Adzer"
  WriteRegStr HKLM "${ENTRY}" URLInfoAbout ${SITE}
  WriteRegStr HKLM "${ENTRY}" InstallLocation $INSTDIR
  WriteRegStr HKLM "${ENTRY}" UninstallString '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${ENTRY}" QuietUninstallString '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${ENTRY}" NoModify 1
  WriteRegDWORD HKLM "${ENTRY}" NoRepair 1
  ${GetSize} $INSTDIR /S=0K $0 $1 $2
  WriteRegDWORD HKLM "${ENTRY}" EstimatedSize $0

  !insertmacro close
  nsExec::Exec '${FIREWALL} add rule name=${NAME} dir=in action=allow program="${EXE}" protocol=TCP remoteip=LocalSubnet'
  Pop $0

  DetailPrint $(sound)
  InitPluginsDir
  SetOutPath "$PLUGINSDIR\cable"
  File /r "${CABLE}\*"
  nsExec::ExecToStack '"${EXE}" install "$PLUGINSDIR\cable"'
  Pop $0
  Pop $1
  SetOutPath $INSTDIR
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "$(failed)$\r$\n$1" /SD IDOK
    Abort
  ${EndIf}
  Exec '"$WINDIR\explorer.exe" "${EXE}"'
SectionEnd

Function offer
  ${If} $updated == 1
  ${AndIfNot} ${FileExists} "${DESKTOP}"
    SendMessage $mui.FinishPage.ShowReadme ${BM_SETCHECK} ${BST_UNCHECKED} 0
  ${EndIf}
FunctionEnd

Function shortcut
  CreateShortcut "${DESKTOP}" "${EXE}"
FunctionEnd

Section Uninstall
  !insertmacro quit
  DetailPrint $(sound)
  nsExec::ExecToStack '"${EXE}" remove'
  Pop $0
  Pop $1
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "$(failed)$\r$\n$1" /SD IDOK
    Abort
  ${EndIf}
  !insertmacro free
  !insertmacro close
  Delete "${MENU}"
  Delete "${DESKTOP}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir $INSTDIR
  DeleteRegKey HKLM "${ENTRY}"
SectionEnd
