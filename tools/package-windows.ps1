$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$name = "espdoctor-0.9.0-beta.1-windows-x86_64"
$dist = Join-Path $PWD "dist"
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("espdoctor-windows-" + [guid]::NewGuid().ToString("N"))
$package = Join-Path $tmp $name
New-Item -ItemType Directory -Force -Path (Join-Path $package "bin") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $package "assets") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $package "completions") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $package "docs") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $package "notices") | Out-Null
New-Item -ItemType Directory -Force -Path $dist | Out-Null

Copy-Item "target\release\espdoctor.exe" (Join-Path $package "bin\espdoctor.exe")
foreach ($file in @("LICENSE", "README.md", "QUICKSTART.md", "CHANGELOG.md", "THIRD-PARTY-NOTICES.md", "CONTRIBUTING.md", "SECURITY.md", "SUPPORT.md", "CODE_OF_CONDUCT.md")) {
    Copy-Item $file $package
}
foreach ($file in @("banner.svg", "logo.svg", "terminal-preview.png")) {
    Copy-Item (Join-Path "assets" $file) (Join-Path $package "assets")
}
foreach ($file in @("_espdoctor", "espdoctor.bash", "espdoctor.fish")) {
    Copy-Item (Join-Path "completions" $file) (Join-Path $package "completions")
}
foreach ($file in @("compatibility.md", "installation.md", "cli-reference.md", "active-diagnostics.md", "hardware-validation.md", "release-0.9.0-beta.1.md", "signal-analysis.md", "protocol-decoding.md", "recording-formats.md", "embedded-debugging.md", "external-probe.md")) {
    Copy-Item (Join-Path "docs" $file) (Join-Path $package "docs")
}

$binary = Join-Path $package "bin\espdoctor.exe"
$commit = (git rev-parse HEAD).Trim()
$diff = git diff-index --quiet HEAD --
$sourceExact = ($LASTEXITCODE -eq 0)
$cargoLockHash = (Get-FileHash "Cargo.lock" -Algorithm SHA256).Hash.ToLowerInvariant()
$binaryHash = (Get-FileHash $binary -Algorithm SHA256).Hash.ToLowerInvariant()
$rustc = (& rustc --version).Trim()
$cargo = (& cargo --version).Trim()
$rustcVv = (& rustc -vV) -join "`n"
$metadataJson = & cargo metadata --locked --offline --format-version 1 | ConvertFrom-Json
$packages = @($metadataJson.packages | Where-Object { $_.source -ne $null } | ForEach-Object {
    [ordered]@{ name = $_.name; version = $_.version; source = $_.source; license = $_.license }
} | Sort-Object name, version)

$provenance = [ordered]@{
    schema_version = 1
    release_version = "0.9.0-beta.1"
    source_commit = $commit
    source_commit_exact = $sourceExact
    rustc = $rustc
    cargo = $cargo
    rustc_host = $rustcVv
    target_triple = "x86_64-pc-windows-msvc"
    build_profile = "release"
    locked_dependencies = $true
    cargo_lock_sha256 = $cargoLockHash
    binary_sha256 = $binaryHash
    platform = [System.Runtime.InteropServices.RuntimeInformation]::OSDescription
}
$provenance | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $package "BUILD-PROVENANCE.json")
[ordered]@{ schema_version = 1; packages = $packages } | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $package "DEPENDENCY-INVENTORY.json")

$manifest = Join-Path $package "SHA256SUMS.txt"
$sumLines = foreach ($file in Get-ChildItem $package -Recurse -File | Sort-Object FullName) {
    $relative = $file.FullName.Substring($package.Length).TrimStart('\', '/').Replace('\', '/')
    if ($relative -ne "SHA256SUMS.txt") {
        $hash = (Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  ./" + $relative
    }
}
Set-Content -Encoding ascii $manifest ($sumLines)

$zip = Join-Path $dist ($name + ".zip")
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path $package -DestinationPath $zip -CompressionLevel Optimal
$zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -Encoding ascii (Join-Path $dist "SHA256SUMS-windows.txt") ("$zipHash  $name.zip`n")

Write-Output ("Created " + $zip)
Write-Output ("SHA256 " + $zipHash)
Remove-Item -Recurse -Force $tmp
