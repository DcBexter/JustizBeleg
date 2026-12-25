//! Programm an die Windows-Taskleiste anheften. Windows fragt dabei selbst noch einmal nach.

use windows::UI::Shell::TaskbarManager;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::{Result, w};

/// Ältere Windows-Versionen erlauben das nur Programmen mit einer Freigabe von Microsoft.
fn gesperrt() -> bool {
    let (mut wert, mut laenge) = (0u32, 4u32);
    // SAFETY: Beide Texte enden mit einer Null (`w!`). `wert` und `laenge` leben länger als der Aufruf, und Windows
    // schreibt höchstens `laenge` = 4 Byte, genau die Größe von `wert`.
    let fehler = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModel\LimitedAccessFeatures\com.microsoft.windows.taskbar.pin"
            ),
            w!("4096B239A7295B635C090E647E867B5707DA6AB6CB78340B01FE4E0C8F4953D4"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut wert).cast()),
            Some(&mut laenge),
        )
    };
    fehler.is_ok() && wert != 0
}

pub fn moeglich() -> bool {
    !gesperrt() && TaskbarManager::GetDefault().and_then(|t| t.IsPinningAllowed()).unwrap_or(false)
}

/// Nur aus dem Fenster heraus aufrufen, solange es im Vordergrund ist.
pub fn anheften() -> Result<()> {
    TaskbarManager::GetDefault()?.RequestPinCurrentAppAsync().map(drop)
}
