# Scan file bytes directly. Text-based scanners can skip native executables.
param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference = 'Stop'
$bytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $Path).Path)
$roots = @($HOME, $env:USERPROFILE, $env:CARGO_HOME, $env:RUSTUP_HOME,
    $env:CARGO_TARGET_DIR, (Resolve-Path "$PSScriptRoot\..").Path)
# Require a directory component so URL schemes and isolated instruction bytes
# cannot masquerade as drive prefixes. Check actual build roots separately.
$patterns = @('[a-z]:/[\w. -]+/[\w.-]', '/(users|home)/[^/\s]+/[.]cargo/')
foreach ($root in $roots) {
    if ($root -and [IO.Path]::IsPathRooted($root)) {
        $patterns += [regex]::Escape($root.Replace('\','/'))
    }
}
foreach ($pass in 0,1,2) {
    # UTF-16 strings may start at either byte alignment.
    if ($pass -eq 0) {
        $text = [Text.Encoding]::UTF8.GetString($bytes)
    } else {
        $offset = $pass - 1
        $text = [Text.Encoding]::Unicode.GetString($bytes,$offset,$bytes.Length-$offset)
    }
    $text = $text.Replace('\','/')
    foreach ($pattern in $patterns) {
        if ($text -match $pattern) {
            throw 'Potential absolute build path in executable. Refusing to package it.'
        }
    }
}
Write-Output 'Executable passed path checks.'
