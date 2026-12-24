# Rechnungen bleiben beim Entfernen erhalten, und alles Eigene liegt in einem Ordner.
# Ruft rust-pakete.yml aus DcBexter/rust-bausteine nach dem Installieren und nach dem Entfernen auf.
param([ValidateSet('installiert', 'entfernt')] $step, $dir)
$daten = "$env:APPDATA\JustizBeleg"
if ($step -eq 'installiert') {
  $null = New-Item "$daten\rechnungen\probe.json" -Force -Value '{}'
} else {
  if (-not (Test-Path "$daten\rechnungen\probe.json")) { throw 'Die eigenen Daten sind weg' }
  $fremd = Get-ChildItem $env:APPDATA, $env:LOCALAPPDATA -Recurse -File -Filter '*justizbeleg*' -ErrorAction Ignore
  if ($fremd) { throw "Außerhalb von ${daten}: $fremd" }
}
