# Rename the product consistently across the project.
# Usage: .\scripts\rename-product.ps1 -Name "LiveTheMusic"
# Preview only: .\scripts\rename-product.ps1 -Name "Another Name" -WhatIf
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [ValidateNotNullOrEmpty()]
    [string]$Name
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$configPath = Join-Path $root 'branding.json'
$scriptPath = (Resolve-Path $PSCommandPath).Path

if (-not (Test-Path -LiteralPath $configPath)) {
    throw "Missing branding.json at $configPath"
}

$newName = $Name.Trim()
if ($newName.Length -gt 80 -or $newName -match '[\r\n\x00-\x1F]') {
    throw 'The product name must be 1–80 characters and cannot contain control characters.'
}

function Get-NameForms([string]$Value) {
    $words = $Value.Trim()
    $words = [regex]::Replace($words, '([a-z0-9])([A-Z])', '$1 $2')
    $words = [regex]::Replace($words, '([A-Z])([A-Z][a-z])', '$1 $2')
    $words = [regex]::Replace($words, '[^\p{L}\p{Nd}]+', ' ').Trim()
    $parts = @($words -split '\s+' | Where-Object { $_ })
    if ($parts.Count -eq 0) { throw "Could not derive safe name forms from '$Value'." }

    $pascal = ($parts | ForEach-Object {
        if ($_.Length -eq 1) { $_.ToUpperInvariant() }
        else { $_.Substring(0, 1).ToUpperInvariant() + $_.Substring(1) }
    }) -join ''
    $kebab = ($parts | ForEach-Object { $_.ToLowerInvariant() }) -join '-'
    $snake = ($parts | ForEach-Object { $_.ToLowerInvariant() }) -join '_'
    $lower = ($parts | ForEach-Object { $_.ToLowerInvariant() }) -join ''
    $upper = $pascal.ToUpperInvariant()

    return [ordered]@{
        Display = $Value.Trim()
        Pascal  = $pascal
        Kebab   = $kebab
        Snake   = $snake
        Lower   = $lower
        Upper   = $upper
    }
}

$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$oldNames = @()
if ($config.productName) { $oldNames += [string]$config.productName }
if ($config.legacyNames) { $oldNames += @($config.legacyNames | ForEach-Object { [string]$_ }) }
$oldNames = @($oldNames | Where-Object { $_ -and $_.Trim() } | Select-Object -Unique)
if ($oldNames.Count -eq 0) { throw 'branding.json must define productName or legacyNames.' }

$newForms = Get-NameForms $newName
# Use a case-sensitive list: LastWave and lastwave must map to different casing.
$replacementMap = [System.Collections.Generic.List[object]]::new()
foreach ($oldName in $oldNames) {
    $oldForms = Get-NameForms $oldName
    foreach ($form in @('Display', 'Pascal', 'Kebab', 'Snake', 'Lower', 'Upper')) {
        $oldValue = [string]$oldForms[$form]
        $newValue = [string]$newForms[$form]
        $alreadyAdded = @($replacementMap | Where-Object { [string]$_.Old -ceq $oldValue }).Count -gt 0
        if ($oldValue -and $oldValue -cne $newValue -and -not $alreadyAdded) {
            $replacementMap.Add([pscustomobject]@{ Old = $oldValue; New = $newValue })
        }
    }
}

# Replace longest tokens first so compound names win over shorter names.
$orderedReplacements = @($replacementMap | Sort-Object { $_.Old.Length } -Descending)
$textExtensions = @(
    '.md', '.txt', '.toml', '.json', '.jsonc', '.yaml', '.yml', '.xml', '.html',
    '.css', '.scss', '.js', '.jsx', '.ts', '.tsx', '.rs', '.ps1', '.properties',
    '.gradle', '.kts', '.svg', '.sql', '.sh', '.bat', '.cmd', '.conf', '.ini',
    '.rc', '.manifest', '.plist', '.lock', '.gitignore', '.gitattributes'
)
$excludedDirectories = @('.git', 'target', 'node_modules', 'dist', 'build', 'coverage', '.next', '.turbo')
$filesChanged = [System.Collections.Generic.List[string]]::new()
$pathsRenamed = [System.Collections.Generic.List[string]]::new()

$files = Get-ChildItem -LiteralPath $root -Recurse -File -Force | Where-Object {
    $full = $_.FullName
    $relative = $full.Substring($root.Length).TrimStart('\', '/')
    $parts = $relative -split '[\\/]'
    $notExcluded = -not ($parts | Where-Object { $excludedDirectories -contains $_ })
    $notTooling = ($full -ne $scriptPath) -and ($full -ne $configPath)
    $notExcluded -and $notTooling -and ($textExtensions -contains $_.Extension.ToLowerInvariant() -or $_.Name -in @('.gitignore', '.gitattributes', '.editorconfig'))
}

foreach ($file in $files) {
    $content = [System.IO.File]::ReadAllText($file.FullName)
    $updated = $content
    foreach ($entry in $orderedReplacements) {
        $updated = $updated.Replace([string]$entry.Old, [string]$entry.New)
    }
    if ($updated -cne $content) {
        if ($PSCmdlet.ShouldProcess($file.FullName, 'Update product-name references')) {
            [System.IO.File]::WriteAllText($file.FullName, $updated, [System.Text.UTF8Encoding]::new($false))
            $filesChanged.Add($file.FullName)
        }
    }
}

# Rename matching files/folders deepest-first, while excluding build outputs and VCS metadata.
$allPaths = @(Get-ChildItem -LiteralPath $root -Recurse -Force | Where-Object {
    $full = $_.FullName
    $relative = $full.Substring($root.Length).TrimStart('\', '/')
    $parts = $relative -split '[\\/]'
    -not ($parts | Where-Object { $excludedDirectories -contains $_ }) -and
        $full -ne $scriptPath -and $full -ne $configPath
} | Sort-Object { $_.FullName.Length } -Descending)

foreach ($item in $allPaths) {
    $newLeaf = $item.Name
    foreach ($entry in $orderedReplacements) {
        $newLeaf = $newLeaf.Replace([string]$entry.Old, [string]$entry.New)
    }
    if ($newLeaf -cne $item.Name) {
        $destination = Join-Path $item.DirectoryName $newLeaf
        if (Test-Path -LiteralPath $destination) {
            throw "Cannot rename '$($item.FullName)': destination already exists at '$destination'. No config update was made."
        }
        if ($PSCmdlet.ShouldProcess($item.FullName, "Rename to $newLeaf")) {
            Rename-Item -LiteralPath $item.FullName -NewName $newLeaf
            $pathsRenamed.Add("$($item.Name) -> $newLeaf")
        }
    }
}

if (-not $WhatIfPreference) {
    $config.productName = $newName
    # Keep legacyNames only when explicitly configured; they are migration aliases,
    # not the canonical app name. Existing historical data paths should not be rewritten.
    $config.legacyNames = @()
    $config | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $configPath -Encoding utf8
}

Write-Host "Product name: $($oldNames -join ', ') -> $newName"
Write-Host "Text files updated: $($filesChanged.Count)"
Write-Host "Paths renamed: $($pathsRenamed.Count)"
