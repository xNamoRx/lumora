!macro NSIS_HOOK_PREINSTALL
  ; stop a running copy so files can be replaced on upgrade
  nsExec::Exec 'taskkill /F /IM lumora.exe /T'
  nsExec::Exec 'taskkill /F /IM OpenRGB.exe /T'
  ; the app used to be called "RGB Studio": remove that install (settings are migrated by the app)
  nsExec::Exec 'taskkill /F /IM rgb-studio.exe /T'
  IfFileExists "$PROGRAMFILES64\RGB Studio\uninstall.exe" 0 +3
    ExecWait '"$PROGRAMFILES64\RGB Studio\uninstall.exe" /S _?=$PROGRAMFILES64\RGB Studio'
    RMDir /r "$PROGRAMFILES64\RGB Studio"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; PawnIO driver (RAM lighting over SMBus) — only if it is not installed yet
  nsExec::ExecToStack 'sc query PawnIO'
  Pop $0
  ${If} $0 != 0
    DetailPrint "Installing PawnIO driver..."
    nsExec::ExecToLog '"$INSTDIR\pawnio\PawnIO_setup.exe" -install -silent'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM lumora.exe /T'
  nsExec::Exec 'taskkill /F /IM OpenRGB.exe /T'
  nsExec::Exec 'powershell -NoProfile -NonInteractive -Command "Unregister-ScheduledTask -TaskName $\'Lumora$\' -Confirm:$$false -ErrorAction SilentlyContinue"'
  nsExec::Exec 'netsh advfirewall firewall delete rule name="Lumora Remote"'
!macroend
