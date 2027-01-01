; What the installer does besides Tauri's own steps (ADR-0044). Tried by scripts/installer_test.py.

!define DM_RUN "Software\Microsoft\Windows\CurrentVersion\Run"
; The name used in crates/platform-win/src/autostart.rs.
!define DM_RUN_NAME "DesktopCompanion"

; Asks a running copy to save and close, and waits up to 10 seconds. If it is still there after that, Tauri's own check,
; which comes next, closes it the hard way.
!macro DM_CLOSE
  Push $R8
  Push $R9
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
    Pop $R8
    ${If} $R8 = 0
      DetailPrint "Asking DeskMuse to save and close..."
      Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --quit'
      ${For} $R9 1 40
        Sleep 250
        nsis_tauri_utils::FindProcessCurrentUser "${MAINBINARYNAME}.exe"
        Pop $R8
        ${If} $R8 <> 0
          ${Break}
        ${EndIf}
      ${Next}
    ${EndIf}
  ${EndIf}
  Pop $R9
  Pop $R8
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro DM_CLOSE
!macroend

; The installer may remove the old version before it puts in the new one. "Start with Windows" survives that: the
; uninstaller sets it aside, and this puts it back.
!macro NSIS_HOOK_POSTINSTALL
  Push $R8
  ReadRegStr $R8 HKCU "${MANUPRODUCTKEY}" "StartWithWindows"
  ${If} $R8 == "1"
    WriteRegStr HKCU "${DM_RUN}" "${DM_RUN_NAME}" '"$INSTDIR\${MAINBINARYNAME}.exe" --autostart'
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "StartWithWindows"
  ${EndIf}
  Pop $R8
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro DM_CLOSE
  ${If} $UpdateMode <> 1
    Push $R8
    ReadRegStr $R8 HKCU "${DM_RUN}" "${DM_RUN_NAME}"
    ; Only if it starts this copy, not a test build kept somewhere else.
    ${If} $R8 == '"$INSTDIR\${MAINBINARYNAME}.exe" --autostart'
      WriteRegStr HKCU "${MANUPRODUCTKEY}" "StartWithWindows" "1"
      DeleteRegValue HKCU "${DM_RUN}" "${DM_RUN_NAME}"
    ${EndIf}
    Pop $R8
    ; "Delete the application data" was ticked: the AI key is kept by Windows, not in the data folder.
    ${If} $DeleteAppDataCheckboxState = 1
      ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --forget-key'
    ${EndIf}
  ${EndIf}
!macroend
