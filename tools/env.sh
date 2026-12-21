# Sourced by the other tools: Windows-side paths derived from the current user, nothing hardcoded.
win_home=$(cd /mnt/c && cmd.exe /c 'echo %USERPROFILE%' 2>/dev/null | tr -d '\r')
win_target="$win_home\\shotmark-rune-target"
wsl_target=$(wslpath "$win_target")
