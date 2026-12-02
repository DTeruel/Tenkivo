$ErrorActionPreference = 'Stop'
$repo = 'DTeruel/Tenkivo'
$store = Join-Path $env:LOCALAPPDATA 'Tenkivo\ReleaseSigning\reader.p12'
$keytool = Join-Path $env:JAVA_HOME 'bin\keytool.exe'
if (!(Test-Path -LiteralPath $keytool)) { throw 'Set JAVA_HOME to your JDK before continuing.' }
if (!(Get-Command gh -ErrorAction SilentlyContinue)) { throw 'Install GitHub CLI and run gh auth login first.' }
gh auth status --active --hostname github.com | Out-Null
if ($LASTEXITCODE) { throw 'Sign in using gh auth login first.' }
$password = Read-Host 'Android signing password (at least 12 characters). Keep it with your backup' -AsSecureString
if ($password.Length -lt 12) { throw 'Use at least 12 characters.' }
try {
    $env:TENKIVO_SETUP_PASSWORD = [Net.NetworkCredential]::new('', $password).Password
    if (!(Test-Path -LiteralPath $store)) {
        New-Item -ItemType Directory -Force -Path (Split-Path $store) | Out-Null
        & $keytool -genkeypair -storetype PKCS12 -keystore $store -storepass:env TENKIVO_SETUP_PASSWORD -alias reader -keyalg RSA -keysize 3072 -validity 12000 -dname 'CN=Tenkivo Reader'
        if ($LASTEXITCODE) { throw 'Could not create the signing key.' }
    }
    & $keytool -list -keystore $store -storepass:env TENKIVO_SETUP_PASSWORD -alias reader | Out-Null
    if ($LASTEXITCODE) { throw 'Could not unlock the existing Reader signing key.' }
    [Convert]::ToBase64String([IO.File]::ReadAllBytes($store)) | gh secret set TENKIVO_ANDROID_KEYSTORE --repo $repo
    if ($LASTEXITCODE) { throw 'Could not set the signing key in GitHub Actions.' }
    $env:TENKIVO_SETUP_PASSWORD | gh secret set TENKIVO_ANDROID_KEYSTORE_PASSWORD --repo $repo
    if ($LASTEXITCODE) { throw 'Could not set the signing password in GitHub Actions.' }
    Write-Host "Android release signing is ready. Back up $store and its password securely."
} finally {
    Remove-Item Env:TENKIVO_SETUP_PASSWORD -ErrorAction SilentlyContinue
    $password.Dispose()
}
