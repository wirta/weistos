# Run from the repository root on Windows x64.
$ErrorActionPreference = 'Stop'
if (!(rustc -vV | Select-String '^host: x86_64-pc-windows-msvc$')) {
    throw 'Use the x86_64-pc-windows-msvc host toolchain.'
}
$metadata = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata' }
$project = $metadata.packages | Where-Object id -eq $metadata.resolve.root
$name = "Weistos-$($project.version)-windows-x64"
$folder = Join-Path $metadata.target_directory "staging-$([guid]::NewGuid())\$name"
$zip = Join-Path $metadata.target_directory "$name.zip"
if ((Test-Path -LiteralPath $zip) -or (Test-Path -LiteralPath "$zip.sha256")) {
    throw "Choose a clean Cargo target directory for packaging. Existing output at $zip"
}
# Encoded arguments preserve spaces in paths. Apply to dependencies as well as the app.
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $workspace = $metadata.workspace_root
    $cargoHome = if ($env:CARGO_HOME) { [IO.Path]::GetFullPath($env:CARGO_HOME) } else { Join-Path $HOME '.cargo' }
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        "--remap-path-prefix=$HOME=/home",
        "--remap-path-prefix=$cargoHome=/cargo",
        "--remap-path-prefix=$workspace=/src",
        "--remap-path-prefix=$($metadata.target_directory)=/build",
        '-Clink-arg=/PDBALTPATH:%_PDB%'
    ) -join [char]31
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Release build failed' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
}
$tree = cargo tree --locked --prefix none --edges normal,build --format '{p}'
if ($LASTEXITCODE) { throw 'Cannot enumerate dependencies' }
$used = $tree | ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique
$licenses = Join-Path $folder 'licenses'
New-Item -ItemType Directory -Path $licenses -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'release\weistos.exe'),'README.md','LICENSE' -Destination $folder
& "$PSScriptRoot\check-paths.ps1" -Path "$folder\weistos.exe"
$index = foreach ($pkg in $metadata.packages) {
    $id = "$($pkg.name) v$($pkg.version)"
    if ($id -notin $used -or $pkg.id -eq $project.id) { continue }
    "$id    $($pkg.license)"
    $root = Split-Path $pkg.manifest_path
    $dest = Join-Path $licenses "$($pkg.name)-$($pkg.version)"
    $files = Get-ChildItem -LiteralPath $root -File | Where-Object Name -Match '^(COPYING|LICENSE|UNLICENSE|NOTICE)'
    if ($files) {
        New-Item -ItemType Directory -Path $dest | Out-Null
        $files | Copy-Item -Destination $dest
    } elseif ($pkg.license -notmatch 'Apache-2\.0' -and $pkg.name -notin 'clipboard-win','i_key_sort','hexf-parse') {
        throw "Review missing license for $id"
    }
    if ($pkg.name -eq 'epaint_default_fonts') {
        Copy-Item "$root\fonts\*.txt" -Destination $licenses
    }
}
$index | Set-Content -Encoding UTF8 (Join-Path $licenses 'dependencies.txt')
# The root LICENSE contains Apache 2.0. These crates omit license texts from the registry.
Invoke-WebRequest -UseBasicParsing https://www.boost.org/LICENSE_1_0.txt -OutFile "$licenses\clipboard-win-BSL.txt"
Invoke-WebRequest -UseBasicParsing https://raw.githubusercontent.com/iShape-Rust/iKeySort/main/LICENSE -OutFile "$licenses\i_key_sort-MIT.txt"
Invoke-WebRequest -UseBasicParsing https://creativecommons.org/publicdomain/zero/1.0/legalcode.txt -OutFile "$licenses\hexf-parse-CC0.txt"
# Some crates timestamp their license files before the ZIP epoch.
Get-ChildItem -LiteralPath $licenses -Recurse -File | Where-Object { $_.LastWriteTime.Year -lt 1980 } |
    ForEach-Object { $_.LastWriteTime = [datetime]::new(1980,1,2) }
Compress-Archive -LiteralPath $folder -DestinationPath $zip
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $name.zip" | Set-Content -Encoding ascii "$zip.sha256"
Write-Output $zip
