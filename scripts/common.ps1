$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
function Invoke-Checked { param([string]$Command, [string[]]$Arguments) & $Command @Arguments; if ($LASTEXITCODE -ne 0) { throw "$Command failed (exit $LASTEXITCODE)" } }
function Test-Tools {
    foreach ($tool in @('git','cargo','rustc','node','npm.cmd')) { if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Missing $tool; see docs/INSTALLATION.md" } }
    & node -e 'const [a,b]=process.versions.node.split(".").map(Number);if(!((a===20&&b>=19)||(a===22&&b>=12)||a>22))process.exit(1)'
    if ($LASTEXITCODE -ne 0) { throw 'Node.js >=20.19.0 or >=22.12.0 is required; see docs/INSTALLATION.md' }
    Invoke-Checked rustc @('--version'); Invoke-Checked cargo @('--version'); Invoke-Checked git @('--version'); Invoke-Checked node @('--version'); Invoke-Checked npm.cmd @('--version')
    if ($Toolchain -like '*gnu*' -and -not (Get-Command gcc -ErrorAction SilentlyContinue)) { throw 'GNU toolchain requires GCC on PATH.' }
}
function Invoke-Cargo { param([string[]]$Arguments) if ($Toolchain) { $Arguments = @("+$Toolchain") + $Arguments }; Invoke-Checked cargo $Arguments }
function Initialize-Workspace {
    if (-not $env:DEVLENS_WEB_DIST) { $env:DEVLENS_WEB_DIST = Join-Path $Root 'apps/web/dist' }
    if (-not $env:DEVLENS_TEMP) { $env:DEVLENS_TEMP = Join-Path $Root '.devlens-workspaces' }
    if ($env:DEVLENS_ROOT -and -not (Test-Path -LiteralPath $env:DEVLENS_ROOT -PathType Container)) { throw 'DEVLENS_ROOT must be a directory.' }
    New-Item -ItemType Directory -Force -Path $env:DEVLENS_TEMP | Out-Null
    $probe = Join-Path $env:DEVLENS_TEMP ('.probe-' + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $probe | Out-Null
    Remove-Item -LiteralPath $probe
}
