$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw '找不到 Visual Studio C++ 建置工具。' }
$env:CMAKE = Join-Path $vs 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
if (-not (Test-Path -LiteralPath $env:CMAKE)) { throw '找不到 Visual Studio 隨附的 CMake。' }
$env:NODE_OPTIONS = '--no-experimental-webstorage'
Set-Location (Split-Path $PSScriptRoot -Parent)
& npm.cmd ci --no-audit --no-fund
if ($LASTEXITCODE) { throw 'npm ci 失敗。' }
& npm.cmd test -- --maxWorkers=2
if ($LASTEXITCODE) { throw '前端測試失敗。' }
& cargo.exe test --locked --lib --manifest-path src-tauri/Cargo.toml
if ($LASTEXITCODE) { throw 'Rust 測試失敗。' }
# Use a file so the JSON survives both Windows PowerShell and npm.cmd argument parsing.
$localConfig = Join-Path ([IO.Path]::GetTempPath()) ("opentypeless-local-$([Guid]::NewGuid()).json")
try {
    [IO.File]::WriteAllText($localConfig, '{"bundle":{"createUpdaterArtifacts":false}}')
    & npm.cmd run tauri -- build --bundles nsis --no-sign --ci --config $localConfig -- --locked
    if ($LASTEXITCODE) { throw 'Windows 安裝包建置失敗。' }
} finally {
    Remove-Item -LiteralPath $localConfig -ErrorAction SilentlyContinue
}
$executable = Join-Path (Get-Location) 'src-tauri\target\release\opentypeless.exe'
$check = Start-Process -FilePath $executable -ArgumentList '--check-prompts' -WorkingDirectory $env:TEMP -Wait -PassThru
if ($check.ExitCode -ne 0) { throw '外部提示詞載入驗證失敗。' }
