$ErrorActionPreference = 'Stop'

# Optional custom LLVM + xwin toolchain directory via environment variable
# (if unset, uses standard Visual Studio Build Tools / Rust toolchain in PATH)
if ($env:SM_BUILD_TOOLS -and (Test-Path -LiteralPath $env:SM_BUILD_TOOLS)) {
    $llvmDir = Get-ChildItem -Path $env:SM_BUILD_TOOLS -Directory -Filter 'llvm-mingw*' | Select-Object -First 1
    $x = Join-Path $env:SM_BUILD_TOOLS 'xwin-cache\xwin'
    if ($llvmDir -and (Test-Path -LiteralPath $x)) {
        $llvmBin = Join-Path $llvmDir.FullName 'bin'
        $env:PATH = "$env:USERPROFILE\.cargo\bin;$llvmBin;$env:PATH"
        $env:LIB = "$x\crt\lib\x86_64;$x\sdk\lib\ucrt\x86_64;$x\sdk\lib\um\x86_64"
        $env:INCLUDE = "$x\crt\include;$x\sdk\include\ucrt;$x\sdk\include\um;$x\sdk\include\shared;$x\sdk\include\winrt"
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "$llvmBin\lld-link.exe"
        $env:CC = "$llvmBin\clang-cl.exe"
        $env:CXX = "$llvmBin\clang-cl.exe"
        $env:AR = "$llvmBin\llvm-lib.exe"
        $env:CFLAGS = "--no-default-config --target=x86_64-pc-windows-msvc -imsvc `"$x\crt\include`" -imsvc `"$x\sdk\include\ucrt`" -imsvc `"$x\sdk\include\um`" -imsvc `"$x\sdk\include\shared`""
        $env:CXXFLAGS = $env:CFLAGS
        $env:RC = "$llvmBin\llvm-rc.exe"
    }
}

# Strip local user/workspace paths from the compiled binary for reproducible, privacy-clean releases
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$remapFlags = @(
    "--remap-path-prefix=$cargoHome=/cargo",
    "--remap-path-prefix=$($env:USERPROFILE)=/user",
    "--remap-path-prefix=$PSScriptRoot=/src"
) -join ' '
$env:RUSTFLAGS = if ($env:RUSTFLAGS) { "$($env:RUSTFLAGS) $remapFlags" } else { $remapFlags }

Set-Location $PSScriptRoot
npx tauri build --no-bundle

$src = Join-Path $PSScriptRoot 'src-tauri\target\release\server-monitor.exe'
$dst = Join-Path $PSScriptRoot 'ServerMonitor.exe'
Copy-Item -LiteralPath $src -Destination $dst -Force
$mb = [math]::Round((Get-Item -LiteralPath $dst).Length / 1MB, 2)
Write-Output "Built: $dst ($mb MB)"
