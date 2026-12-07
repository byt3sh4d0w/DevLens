param([string]$Toolchain = 'stable-x86_64-pc-windows-gnu')
. "$PSScriptRoot/common.ps1"
Push-Location $Root
try {
    Test-Tools
    Write-Host "Project: $Root"
    foreach ($f in @('Cargo.lock','apps/web/package-lock.json','apps/web/dist/index.html')) { Write-Host "$f present: $(Test-Path -LiteralPath $f)" }
    foreach ($name in @('DEVLENS_ROOT','DEVLENS_TEMP','DEVLENS_WEB_DIST','DEVLENS_CLONE_TIMEOUT_SECS','CARGO_TARGET_DIR')) { Write-Host "$name = $([Environment]::GetEnvironmentVariable($name))" }
    Invoke-Checked node @('-e','const s=require("net").connect(7878,"127.0.0.1");s.on("connect",()=>{console.log("Port 7878 occupied");s.end()});s.on("error",()=>console.log("No listener detected on 7878"))')
} finally { Pop-Location }
