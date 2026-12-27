; Erle's installer for Windows. It asks nothing: it puts Erle under the person's own programs,
; without an administrator, and opens it. The notes and settings are never touched, not when
; Erle is removed either.
;   makensis -DVERSION=0.1.0 '-DFROM=target\Erle-windows\*' -DOUT=target/Erle-setup.exe packaging/windows/erle.nsi
; Built on Linux, FROM is written with the other strokes. With /S it is quiet, and does not open Erle.
Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!cd ../..
Name "Erle"
OutFile "${OUT}"
Icon "packaging/icon/erle.ico"
UninstallIcon "packaging/icon/erle.ico"
BrandingText " "
InstallDir "$LOCALAPPDATA\Programs\Erle"
ShowInstDetails nevershow
ShowUninstDetails nevershow
AutoCloseWindow true
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Erle"
VIAddVersionKey "FileDescription" "Erle"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "The Erle authors"
!define ENTRY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Erle"

Page instfiles
UninstPage instfiles

; An Erle that is open is asked to close, which writes down what was typed. Its service ends with it.
!macro Close un
Function ${un}Close
    StrCpy $1 0
    ${un}again:
        FileOpen $0 "$INSTDIR\bin\erle-service.exe" a
        IfErrors 0 ${un}free
        IfFileExists "$INSTDIR\bin\erle-service.exe" 0 ${un}done
        nsExec::Exec 'taskkill /IM Erle.exe'
        Pop $0
        Sleep 1000
        IntOp $1 $1 + 1
        ClearErrors
        IntCmp $1 20 0 ${un}again 0
        SetErrorLevel 2
        MessageBox MB_OK "Erle is open. Close it, and try again." /SD IDOK
        Abort
    ${un}free:
        FileClose $0
    ${un}done:
        ClearErrors
FunctionEnd
!macroend
!insertmacro Close ""
!insertmacro Close "un."

Section
    Call Close
    ; What an earlier Erle had and this one does not would stay otherwise.
    RMDir /r "$INSTDIR\bin"
    RMDir /r "$INSTDIR\lib"
    RMDir /r "$INSTDIR\share"
    RMDir /r "$INSTDIR\fonts"
    RMDir /r "$INSTDIR\licences"
    SetOutPath "$INSTDIR"
    File /r "${FROM}"
    WriteUninstaller "$INSTDIR\Remove Erle.exe"
    SetOutPath "$INSTDIR\bin"
    CreateShortcut "$SMPROGRAMS\Erle.lnk" "$INSTDIR\bin\Erle.exe" "" "$INSTDIR\erle.ico"
    ; Pressed in any program: once to talk, and once more to have it typed there.
    CreateShortcut "$SMPROGRAMS\Speak with Erle.lnk" "$INSTDIR\bin\Erle.exe" "say" "$INSTDIR\erle.ico" 0 SW_SHOWNORMAL CONTROL|ALT|F8
    WriteRegStr HKCU "${ENTRY}" "DisplayName" "Erle"
    WriteRegStr HKCU "${ENTRY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${ENTRY}" "DisplayIcon" "$INSTDIR\erle.ico"
    WriteRegStr HKCU "${ENTRY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${ENTRY}" "UninstallString" '"$INSTDIR\Remove Erle.exe"'
    WriteRegStr HKCU "${ENTRY}" "QuietUninstallString" '"$INSTDIR\Remove Erle.exe" /S'
    WriteRegDWORD HKCU "${ENTRY}" "NoModify" 1
    WriteRegDWORD HKCU "${ENTRY}" "NoRepair" 1
    SectionGetSize 0 $0
    WriteRegDWORD HKCU "${ENTRY}" "EstimatedSize" $0
SectionEnd

Function .onInstSuccess
    IfSilent +2
    Exec '"$INSTDIR\bin\Erle.exe"'
FunctionEnd

Section "Uninstall"
    Call un.Close
    RMDir /r "$INSTDIR\bin"
    RMDir /r "$INSTDIR\lib"
    RMDir /r "$INSTDIR\share"
    RMDir /r "$INSTDIR\fonts"
    RMDir /r "$INSTDIR\licences"
    Delete "$INSTDIR\erle.ico"
    Delete "$INSTDIR\Remove Erle.exe"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\Erle.lnk"
    Delete "$SMPROGRAMS\Speak with Erle.lnk"
    DeleteRegKey HKCU "${ENTRY}"
SectionEnd
