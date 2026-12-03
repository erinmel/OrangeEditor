# Publishes the Windows x64 executable on its own, copies it somewhere fresh and
# launches it. Unsigned previews only: signing is not set up yet (tools/release/README.md).
param(
    [Parameter(Mandatory)][string]$BinaryPath,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Commit
)
. "$PSScriptRoot/common.ps1"

Assert-UnsignedPreview 'Windows'
$output = Initialize-Output $OutputDirectory

# The download is the program itself: one self-contained executable, no archive.
$package = Join-Path $output "orange-editor-$Version-windows-x86_64.exe"
Copy-Item -LiteralPath $BinaryPath -Destination $package

# Installation: copy the published file to a new folder, as a person saving the
# download would, and launch that copy.
$program = Join-Path (New-WorkDirectory 'windows-install') 'orange-editor.exe'
Copy-Item -LiteralPath $package -Destination $program
$launch = Test-Launch $program

Write-Receipt $output 'x86_64-pc-windows-msvc' $Version $Commit ([ordered]@{
    signature    = $false
    timestamp    = $false
    installation = $true
    launch       = $launch
})
