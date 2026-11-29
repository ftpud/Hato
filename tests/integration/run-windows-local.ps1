# Run a headless driver against hato.exe on native Windows (projects in C:\ folders, no WSL).
#   powershell -File tests\integration\run-windows-local.ps1 -Driver tests\integration\windows-local.js
#   ... -Hato dist\windows\Hato\hato.exe          # a packaged build instead of target\debug\hato.exe
# The driver's HATO_T_* variables are passed through the environment; the data directory is
# temporary and removed afterwards unless -Keep is given. Exit code: 0 when every check passed.
param(
  [Parameter(Mandatory = $true)][string]$Driver,
  [string]$Hato = "",
  [string]$DataDir = "",
  [switch]$Keep
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $here '..\..')).Path
if (-not $Hato) { $Hato = Join-Path $repo 'target\debug\hato.exe' }
if (-not (Test-Path -LiteralPath $Hato -PathType Leaf)) { throw "hato.exe not found: $Hato (cargo build, or pass -Hato)" }
$Hato = (Resolve-Path -LiteralPath $Hato).Path
# A build in this checkout uses its modules (Hato-plugins); a package uses its own folder.
$repoRoot = if ($Hato -like (Join-Path $repo 'target\*')) { $repo } else { Split-Path -Parent $Hato }
$temp = Join-Path ([IO.Path]::GetTempPath()) ("hato-win-local-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Force -Path $temp | Out-Null
if (-not $DataDir) { $DataDir = Join-Path $temp 'data' }
$script = Join-Path $temp 'driver.js'
$lib = [IO.File]::ReadAllText((Join-Path $here 'lib.js'))
$body = [IO.File]::ReadAllText((Resolve-Path $Driver).Path)
[IO.File]::WriteAllText($script, $lib + "`n" + $body, (New-Object Text.UTF8Encoding $false))
if (-not $env:HATO_T_TMP) { $env:HATO_T_TMP = $temp }
try {
  # The driver's report is the verdict: a kernel that never ran it (plugin setup failed) is a failure.
  # Windows PowerShell 5.1 turns native stderr lines into errors under 'Stop'.
  $ErrorActionPreference = 'Continue'
  $output = & $Hato --repo-root $repoRoot --data-dir $DataDir --headless-script $script 2>&1 | ForEach-Object { "$_" }
  $code = $LASTEXITCODE
  $ErrorActionPreference = 'Stop'
  $output | Write-Output
  if ($code -eq 0 -and -not ($output -match 'passed|PASS ')) { Write-Output 'run-windows-local: the driver produced no report'; $code = 1 }
} finally {
  # A headless kernel that fails mid-run must not keep files locked for the cleanup.
  Get-CimInstance Win32_Process -Filter "Name='hato.exe'" | Where-Object { $_.CommandLine -like "*$temp*" } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  if (-not $Keep) { Remove-Item -Recurse -Force -LiteralPath $temp -ErrorAction SilentlyContinue }
}
exit $code
