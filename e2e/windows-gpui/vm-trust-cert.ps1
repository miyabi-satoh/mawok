#Requires -Version 7
# VM の中で、vm-checks の流し手 (vm.ps1 run -AdminScript) が、確認の前に昇格したセッションで実行する (scripts/gpui-windows-vm-check.ps1 が渡す)。
# 試しの署名の証明書 (公開鍵だけ) を LocalMachine\TrustedPeople に入れ、試しの MSIX を入れられるようにする (haruka の scripts/vm-trust-cert.ps1 と同じ)
$ErrorActionPreference = 'Stop'
$cer = Join-Path $env:VM_CHECKS_FILES 'test-cert.cer'
& certutil.exe -f -addstore TrustedPeople $cer
exit $LASTEXITCODE
