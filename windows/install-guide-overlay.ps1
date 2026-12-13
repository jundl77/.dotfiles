[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Guide Overlay requires Windows.' }
$repoRoot = Split-Path -Parent $PSScriptRoot
$projectRoot = Join-Path $repoRoot 'tools\guide-overlay'
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    $cargoPath = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (-not (Test-Path -LiteralPath $cargoPath)) { throw 'Install the Rust MSVC toolchain before building Guide Overlay.' }
} else { $cargoPath = $cargo.Source }

Push-Location $projectRoot
try {
    & $cargoPath build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Guide Overlay build failed.' }
    $metadataJson = & $cargoPath metadata --no-deps --format-version 1 --offline
    if ($LASTEXITCODE -ne 0) { throw 'Could not locate the Cargo build output.' }
    $metadata = $metadataJson | ConvertFrom-Json
    $builtExe = Join-Path $metadata.target_directory 'release\guide-overlay.exe'
} finally { Pop-Location }

$installDir = Join-Path $env:USERPROFILE 'AppData\Local\Programs\GuideOverlay'
New-Item -ItemType Directory -Force -Path $installDir | Out-Null
$installedExe = Join-Path $installDir 'guide-overlay.exe'
# A running copy is deliberately not stopped: finish using it before updating.
Copy-Item -LiteralPath $builtExe -Destination $installedExe -Force
if ((Get-FileHash -LiteralPath $builtExe).Hash -ne (Get-FileHash -LiteralPath $installedExe).Hash) {
    throw 'Installed executable does not match the build.'
}

$codexDir = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $env:USERPROFILE '.codex' }
New-Item -ItemType Directory -Force -Path $codexDir | Out-Null
$agentsPath = Join-Path $codexDir 'AGENTS.md'
$begin = '<!-- guide-overlay:start -->'
$end = '<!-- guide-overlay:end -->'
$instructions = [IO.File]::ReadAllText((Join-Path $repoRoot 'codex\guide-overlay.md')).Trim()
$instructions += "`r`n`r`nInstalled from dotfiles checkout: $repoRoot"
$block = $begin + "`r`n" + $instructions + "`r`n" + $end
$existing = if (Test-Path -LiteralPath $agentsPath) { [IO.File]::ReadAllText($agentsPath) } else { '' }
$beginCount = [regex]::Matches($existing, [regex]::Escape($begin)).Count
$endCount = [regex]::Matches($existing, [regex]::Escape($end)).Count
if ($beginCount -ne $endCount -or $beginCount -gt 1) { throw 'Global instructions have malformed Guide Overlay markers; left unchanged.' }
if ($beginCount -eq 1) {
    $start = $existing.IndexOf($begin)
    $finish = $existing.IndexOf($end)
    if ($finish -lt $start) { throw 'Global instructions have reversed markers; left unchanged.' }
    $updated = $existing.Substring(0, $start) + $block + $existing.Substring($finish + $end.Length)
} else {
    $updated = if ($existing.Length) { $existing.TrimEnd() + "`r`n`r`n" + $block + "`r`n" } else { $block + "`r`n" }
}
if ($updated -ne $existing) {
    if (Test-Path -LiteralPath $agentsPath) {
        $backupPath = Join-Path $installDir ('AGENTS.md.backup-' + [guid]::NewGuid().ToString('N'))
        Copy-Item -LiteralPath $agentsPath -Destination $backupPath
    }
    [IO.File]::WriteAllText($agentsPath, $updated, [Text.UTF8Encoding]::new($false))
}
Write-Output "Installed Guide Overlay: $installedExe"
Write-Output "Updated Codex instructions: $agentsPath"
Write-Output 'New Codex sessions can discover the overlay. No startup task or network service was created.'
