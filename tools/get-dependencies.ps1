# Lists what Deadlocked Mod Studio needs and offers to download what is missing, one program at a time.
# Everything comes through winget (Windows' own package manager) from each maker's own site.
param([switch]$Check)
$programs = @($env:ProgramW6432, $env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { $_ } | Select-Object -Unique
function Find-OnPath($exe) { Get-Command $exe -CommandType Application -All -ErrorAction SilentlyContinue | Where-Object { $_.Source -notlike '*WindowsApps*' } | Select-Object -First 1 }
function Find-File($under, $pattern) { foreach ($u in $under) { if ($u) { $f = Get-ChildItem -Path (Join-Path $u $pattern) -ErrorAction SilentlyContinue | Select-Object -First 1; if ($f) { return $f } } } }
function Find-CppTools {
    foreach ($p in $programs) {
        $w = Join-Path $p 'Microsoft Visual Studio\Installer\vswhere.exe'
        if (Test-Path $w) { return (& $w -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath) }
    }
}
$list = @(
    @{ Name = 'Python 3'; Why = 'needed: runs the game''s own tools'; Id = 'Python.Python.3.13'; Page = 'https://www.python.org/downloads/'
       Find = { (Find-OnPath 'python.exe') -or (Find-File ($programs + "$env:LOCALAPPDATA\Programs\Python" + "$env:SystemDrive\") 'Python3*\python.exe') } }
    @{ Name = 'LLVM (clang)'; Why = 'for code mods and the live link'; Id = 'LLVM.LLVM'; Page = 'https://github.com/llvm/llvm-project/releases'
       Find = { (Find-OnPath 'clang.exe') -or (Find-File $programs 'LLVM\bin\clang.exe') } }
    @{ Name = 'C++ build tools'; Why = 'for code mods, the live link and building Mod Studio (several GB)'; Id = 'Microsoft.VisualStudio.2022.BuildTools'; Page = 'https://visualstudio.microsoft.com/downloads/'
       More = @('--override', '--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'); Find = { Find-CppTools } }
    @{ Name = 'Rust'; Why = 'only to build Mod Studio from its source'; Id = 'Rustlang.Rustup'; Page = 'https://rustup.rs/'
       Find = { (Find-OnPath 'cargo.exe') -or (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe") } }
    @{ Name = 'Blender'; Why = 'only to remodel in Blender'; Id = 'BlenderFoundation.Blender'; Page = 'https://www.blender.org/download/'
       Find = { (Find-OnPath 'blender.exe') -or (Find-File $programs 'Blender Foundation\*\blender.exe') } }
)
$missing = @()
foreach ($d in $list) {
    if (& $d.Find) { Write-Host ('  [ok]      {0}' -f $d.Name) -ForegroundColor Green }
    else { Write-Host ('  [missing] {0} - {1}' -f $d.Name, $d.Why) -ForegroundColor Yellow; $missing += $d }
}
if ($Check) { exit $missing.Count }
if (-not $missing) { Write-Host 'All of it is on this PC.'; exit 0 }
$winget = Get-Command winget -ErrorAction SilentlyContinue
$failed = 0
foreach ($d in $missing) {
    Write-Host ''
    if ((Read-Host ('Download and install {0}? {1}. (y/n)' -f $d.Name, $d.Why)) -notmatch '^\s*y') { continue }
    if (-not $winget) { Write-Host 'winget is not on this PC, so the download page opens instead.'; Start-Process $d.Page; continue }
    $more = @(); if ($d.More) { $more = $d.More }
    # winget shows the maker's terms itself where there are any.
    & winget install --exact --id $d.Id --source winget @more
    if (& $d.Find) { Write-Host ('{0} is installed.' -f $d.Name) -ForegroundColor Green }
    else { Write-Host ('{0} was not found afterwards. Its own page: {1}' -f $d.Name, $d.Page) -ForegroundColor Yellow; $failed++ }
}
Write-Host ''
Write-Host 'Done. In Mod Studio: Settings, "Check this PC".'
exit $failed
