; Erle's installer for Windows. It asks nothing: it puts Erle under the person's own programs,
; without an administrator, and opens it. The notes and settings are never touched, not when
; Erle is removed either.
;   makensis -DVERSION=0.1.0 '-DFROM=target\Erle-windows\*' -DOUT=target/Erle-setup.exe packaging/windows/erle.nsi
; Built on Linux, FROM is written with the other strokes. With /S it is quiet, and does not open Erle.
; Erle starts it with /S /UPDATE when it has closed, to put in a new version of itself: docs/updates.md.
; The new one is unpacked beside the old, and shown to work, and then the two folders change names.
; So however this is stopped, there is a whole Erle, or one that is put back at the next sign-in.
Unicode true
!include LogicLib.nsh
!include FileFunc.nsh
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
!define ONCE "Software\Microsoft\Windows\CurrentVersion\RunOnce"

Page instfiles
UninstPage instfiles

; "yes" when Erle itself started this.
Var Update

; $2 is "open" if this program runs: then it cannot be opened to be written.
!macro Runs FILE
    ${If} ${FileExists} "${FILE}"
        ClearErrors
        FileOpen $0 "${FILE}" a
        ${If} ${Errors}
            StrCpy $2 "open"
        ${Else}
            FileClose $0
        ${EndIf}
    ${EndIf}
!macroend

!macro Open FOLDER
    StrCpy $2 ""
    !insertmacro Runs "${FOLDER}\bin\erle-service.exe"
    !insertmacro Runs "${FOLDER}\bin\Erle.exe"
!macroend

; An Erle that is open is asked to close, which writes down what was typed. Its service ends with it.
!macro Close un
Function ${un}Close
    StrCpy $1 0
    ${Do}
        !insertmacro Open "$INSTDIR"
        ${If} $2 == ""
            ${ExitDo}
        ${EndIf}
        ${If} $1 >= 20
            RMDir /r "$INSTDIR.new"
            SetErrorLevel 2
            MessageBox MB_OK "Erle is open. Close it, and try again." /SD IDOK
            Abort
        ${EndIf}
        nsExec::Exec 'taskkill /IM Erle.exe'
        Pop $0
        Sleep 1000
        IntOp $1 $1 + 1
    ${Loop}
    ClearErrors
FunctionEnd
!macroend
!insertmacro Close ""
!insertmacro Close "un."

; What Erle has in a folder of its own.
!macro Parts FOLDER
    RMDir /r "${FOLDER}\bin"
    RMDir /r "${FOLDER}\lib"
    RMDir /r "${FOLDER}\share"
    RMDir /r "${FOLDER}\fonts"
    RMDir /r "${FOLDER}\licences"
    Delete "${FOLDER}\erle.ico"
    Delete "${FOLDER}\Remove Erle.exe"
!macroend

; Throw away the old one. What somebody else put in its folder goes to the new one's. If it was
; opened just before its folder changed names, it is left until the next time.
Function Clean
    !insertmacro Open "$INSTDIR.old"
    ${If} $2 == ""
    ${AndIf} ${FileExists} "$INSTDIR.old\*.*"
        !insertmacro Parts "$INSTDIR.old"
        FindFirst $0 $1 "$INSTDIR.old\*.*"
        ${DoWhile} $1 != ""
            ${If} $1 != "."
            ${AndIf} $1 != ".."
                Rename "$INSTDIR.old\$1" "$INSTDIR\$1"
            ${EndIf}
            FindNext $0 $1
        ${Loop}
        FindClose $0
        RMDir "$INSTDIR.old"
    ${EndIf}
    ClearErrors
FunctionEnd

; Nothing was changed. An Erle that started this reads why, when it is opened the next time.
!macro Leave WHY SAID
    RMDir /r "$INSTDIR.new"
    ${If} ${FileExists} "$INSTDIR\bin\Erle.exe"
        DeleteRegValue HKCU "${ONCE}" "Erle"
    ${EndIf}
    ${If} $Update == "yes"
    ${AndIf} ${FileExists} "$EXEDIR\latest.json"
        FileOpen $0 "$EXEDIR\went" w
        FileWrite $0 "${WHY}"
        FileClose $0
    ${EndIf}
    SetErrorLevel 2
    MessageBox MB_OK "${SAID}" /SD IDOK
    Abort
!macroend

Function .onInit
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/UPDATE" $1
    ${IfNot} ${Errors}
        StrCpy $Update "yes"
    ${EndIf}
    ; Two at once would unpack in the same place. An update leaves it to the one that is at it.
    System::Call 'kernel32::CreateMutex(p 0, i 1, t "Local\Erle-setup") p .r0 ?e'
    Pop $1
    ${If} $1 = 183
        ${If} $Update == "yes"
            Quit
        ${EndIf}
        System::Call 'kernel32::WaitForSingleObject(p r0, i 180000)'
    ${EndIf}
    ClearErrors
FunctionEnd

Section
    ; A folder that some program stands in cannot change its name, and this may have been started in one.
    SetOutPath "$TEMP"
    ; It was stopped between the two names the last time. The one that worked is back first.
    ${IfNot} ${FileExists} "$INSTDIR\bin\Erle.exe"
    ${AndIf} ${FileExists} "$INSTDIR.old\bin\Erle.exe"
        RMDir "$INSTDIR"
        Rename "$INSTDIR.old" "$INSTDIR"
    ${EndIf}
    ; Until the names change the old one is as it was, and can be opened and used.
    RMDir /r "$INSTDIR.new"
    ClearErrors
    SetOutPath "$INSTDIR.new"
    File /r "${FROM}"
    WriteUninstaller "$INSTDIR.new\Remove Erle.exe"
    SetOutPath "$TEMP"
    ${If} ${Errors}
        !insertmacro Leave "failed" "Erle couldn't be unpacked. Nothing was changed."
    ${EndIf}
    nsExec::Exec /TIMEOUT=120000 '"$INSTDIR.new\bin\erle-service.exe" try ${VERSION}'
    Pop $0
    ; 75 is that no answer came in time. The computer may only be busy.
    ${If} $0 == "75"
    ${OrIf} $0 == "timeout"
        !insertmacro Leave "failed" "Erle didn't start in time. Nothing was changed. Try again."
    ${EndIf}
    ${If} $0 != "0"
        !insertmacro Leave "broken" "This Erle doesn't work on this computer. Nothing was changed."
    ${EndIf}
    ${If} $Update == "yes"
        ; The writer has opened Erle again, or speaks with it. It is put in when they are done.
        !insertmacro Open "$INSTDIR"
        ${If} $2 == "open"
            !insertmacro Leave "open" ""
        ${EndIf}
    ${Else}
        Call Close
    ${EndIf}
    Call Clean
    ; If the computer goes off from here on, this is done again at the next sign-in.
    WriteRegStr HKCU "${ONCE}" "Erle" '"$EXEPATH" /S /UPDATE'
    StrCpy $1 0
    ${Do}
        ClearErrors
        ${If} ${FileExists} "$INSTDIR\*.*"
            Rename "$INSTDIR" "$INSTDIR.old"
        ${EndIf}
        ${IfNot} ${Errors}
            Rename "$INSTDIR.new" "$INSTDIR"
            ${IfNot} ${Errors}
                ${ExitDo}
            ${EndIf}
            Rename "$INSTDIR.old" "$INSTDIR"
        ${EndIf}
        IntOp $1 $1 + 1
        ${If} $1 >= 20
            !insertmacro Leave "failed" "Erle couldn't be put in. Restart the computer, and try again."
        ${EndIf}
        Sleep 500
    ${Loop}
    Call Clean
    SetOutPath "$INSTDIR\bin"
    ; The ones that are there lead to the new one, and one that the writer threw away stays away.
    ; Only an install that was stopped halfway has never made them.
    ReadRegStr $0 HKCU "${ENTRY}" "DisplayVersion"
    ${If} $Update == ""
    ${OrIf} $0 == ""
        CreateShortcut "$SMPROGRAMS\Erle.lnk" "$INSTDIR\bin\Erle.exe" "" "$INSTDIR\erle.ico"
        ; Pressed in any program: once to talk, and once more to have it typed there.
        CreateShortcut "$SMPROGRAMS\Speak with Erle.lnk" "$INSTDIR\bin\Erle.exe" "say" "$INSTDIR\erle.ico" 0 SW_SHOWNORMAL CONTROL|ALT|F8
    ${EndIf}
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
    DeleteRegValue HKCU "${ONCE}" "Erle"
SectionEnd

Function .onInstSuccess
    IfSilent +2
    Exec '"$INSTDIR\bin\Erle.exe"'
FunctionEnd

Section "Uninstall"
    Call un.Close
    !insertmacro Parts "$INSTDIR"
    !insertmacro Parts "$INSTDIR.old"
    RMDir "$INSTDIR.old"
    RMDir /r "$INSTDIR.new"
    RMDir /r "$LOCALAPPDATA\erle\update"
    DeleteRegValue HKCU "${ONCE}" "Erle"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\Erle.lnk"
    Delete "$SMPROGRAMS\Speak with Erle.lnk"
    DeleteRegKey HKCU "${ENTRY}"
SectionEnd
