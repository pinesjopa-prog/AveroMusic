!macro NSIS_HOOK_PREINSTALL
  nsExec::ExecToLog 'taskkill /F /IM avero-music.exe'
  Sleep 400
!macroend
