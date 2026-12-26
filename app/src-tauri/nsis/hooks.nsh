; The per-user default, $LOCALAPPDATA\KnightSight, holds the notes, the rounds and the own
; desk. The program goes beside the other per-user programs, so installing or uninstalling it
; never touches that data. .onGUIInit moves the directory page's default, and the install
; section moves a silent install. PRODUCTNAME is not defined yet where this file is included.

!define MUI_CUSTOMFUNCTION_GUIINIT KnightSightProgramFolder

Function KnightSightProgramFolder
  ${If} $INSTDIR == "$LOCALAPPDATA\KnightSight"
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\KnightSight"
  ${EndIf}
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  ${If} $INSTDIR == "$LOCALAPPDATA\KnightSight"
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\KnightSight"
    SetOutPath $INSTDIR
  ${EndIf}
!macroend
