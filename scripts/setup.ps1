param([string]$Toolchain = 'stable-x86_64-pc-windows-gnu', [switch]$Release)
. "$PSScriptRoot/common.ps1"
Push-Location $Root
try {
    Test-Tools
    Invoke-Checked npm.cmd @('--prefix','apps/web','ci')
    Invoke-Checked npm.cmd @('--prefix','apps/web','run','build')
    $flags = @('build','--locked','-p','devlens-api'); if ($Release) { $flags += '--release' }
    Invoke-Cargo $flags
    Write-Host 'Setup complete.'
} finally { Pop-Location }
