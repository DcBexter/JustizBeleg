; ISCC /DVersion=1.7.1 packaging\windows.iss
; Der gemeinsame Teil liegt in https://github.com/DcBexter/rust-bausteine, hier steht nur, was JustizBeleg eigen ist.
; Auf dem eigenen Rechner vorher: git clone https://github.com/DcBexter/rust-bausteine .gemeinsam
#define Id "1FA26089-DF71-458C-82B9-4C88EC5D3B33"
#define Name "JustizBeleg"
#define Programm "justizbeleg"
#define NurDeutsch

#include "..\.gemeinsam\installer\basis.iss"
