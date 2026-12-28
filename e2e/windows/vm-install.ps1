#Requires -Version 7
# VM の中で、写した MSIX を入れる (vm-guest.ps1 と scripts/capture/windows-guest.ps1 が呼ぶ)
param([Parameter(Mandatory)][string]$Msix)
$ErrorActionPreference = 'Stop'
# FIX: PowerShell 7 では Windows 10 の Appx のモジュールを読めない (0x80131539) ので、Windows PowerShell で入れる
& powershell.exe -NoProfile -Command "Add-AppxPackage -Path '$Msix'"
if ($LASTEXITCODE) { throw "MSIX を入れられません (exit $LASTEXITCODE)" }
