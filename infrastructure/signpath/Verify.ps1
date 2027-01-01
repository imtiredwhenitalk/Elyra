[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('binaries','installers')][string]$Phase,
    [Parameter(Mandatory)][string]$Directory,
    [Parameter(Mandatory)][string]$Publisher
)
$ErrorActionPreference = 'Stop'
$names = if ($Phase -eq 'binaries') {
    'tauri-app.exe', 'Elyra-Launcher-x64.exe'
} else {
    'Elyra-latest-x64.msi', 'Elyra-latest-x64-setup.exe'
}
$entries = @(Get-ChildItem -LiteralPath $Directory -Force)
if ($entries.Count -ne $names.Count) { throw "Unexpected number of $Phase artifacts" }
foreach ($entry in $entries) {
    if ($entry.PSIsContainer -or $entry.LinkType -or $entry.Name -cnotin $names -or !$entry.Length) {
        throw "Unexpected $Phase artifact"
    }
    $signature = Get-AuthenticodeSignature -LiteralPath $entry.FullName
    if ($signature.Status -ne 'Valid' -or $signature.SignatureType -ne 'Authenticode' -or
        !$signature.SignerCertificate -or !$signature.TimeStamperCertificate) {
        throw "Missing or invalid timestamped Authenticode signature on $($entry.Name)"
    }
    $name = $signature.SignerCertificate.GetNameInfo(
        [System.Security.Cryptography.X509Certificates.X509NameType]::SimpleName, $false)
    if ($name -cne $Publisher) { throw "Unexpected publisher on $($entry.Name)" }
    Write-Host "Verified $($entry.Name) signed by $name"
}
