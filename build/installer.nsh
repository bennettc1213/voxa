!macro customCheckAppRunning
  InitPluginsDir
  File /oname=$PLUGINSDIR\prepare-update.ps1 "${BUILD_RESOURCES_DIR}\prepare-update.ps1"
  nsExec::Exec /TIMEOUT=30000 `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\prepare-update.ps1" -ExecutablePath "$INSTDIR\${APP_EXECUTABLE_FILENAME}"`
  Pop $0
  ${if} $0 != 0
    MessageBox MB_OK|MB_ICONSTOP|MB_TOPMOST "Voxa could not safely close the installed app. Close Voxa and retry the update."
    SetErrorLevel 2
    Quit
  ${endIf}
!macroend
