param([string]$Toolchain = 'stable-x86_64-pc-windows-gnu', [string]$RootDir, [switch]$Release)
. "$PSScriptRoot/common.ps1"
if ($RootDir) {
    if (-not (Test-Path -LiteralPath $RootDir -PathType Container)) { throw "Provided -RootDir does not exist: $RootDir" }
    $env:DEVLENS_ROOT = (Resolve-Path -LiteralPath $RootDir).Path
}
Push-Location $Root
try {
    Test-Tools
    Initialize-Workspace
    if (-not (Test-Path -LiteralPath (Join-Path $env:DEVLENS_WEB_DIST 'index.html') -PathType Leaf)) {
        if ($env:DEVLENS_WEB_DIST -ne (Join-Path $Root 'apps/web/dist')) { throw 'Custom frontend directory is missing index.html.' }
        Invoke-Checked npm.cmd @('--prefix','apps/web','ci')
        Invoke-Checked npm.cmd @('--prefix','apps/web','run','build')
    }
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,7878)
    try { $listener.Start() } catch { throw 'Cannot bind 127.0.0.1:7878. Check for an existing server.' } finally { $listener.Stop() }
    $flags = @('run','--locked','-p','devlens-api'); if ($Release) { $flags += '--release' }
    Invoke-Cargo $flags
} finally { Pop-Location }
