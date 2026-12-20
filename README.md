# RAMWatch 1.0 for Windows x64

Build the installer using the [Windows build instructions](#build-on-windows-x64) below. Run `RAMWatch-Setup.exe` to install for the current user or update a previous copy. Setup adds RAMWatch to Start and starts the tray monitor at sign-in. The installer is unsigned.

Open RAMWatch from Start or left-click its percentage near the clock. Look under Show hidden icons if necessary. The dashboard follows the Windows app theme. The graph fills over five minutes using actual samples. Click the automatic cleanup row to pause or resume. Tab moves between controls. Space or Enter activates the focused control.

Closing the dashboard or pressing Escape hides it. Right-click the tray percentage for the menu, including Exit. A pause lasts until you resume or restart RAMWatch.

![RAMWatch dashboard showing live memory usage and automatic cleanup](dashboard.png)

## How cleanup works

Every five seconds RAMWatch checks physical memory. If less than 10% stays available for 30 seconds, it looks for a supported process with at least 64 MiB resident and all its visible windows minimized for at least two minutes. It asks Windows to trim the largest qualifying process, then waits at least five minutes before trying another trim. It skips processes without visible windows, including most browser helpers. Supported process names are listed in eligible() in src/main.rs.

A trim can reduce resident memory temporarily. It does not reduce the app's underlying allocations or fix leaks. A minimized app can still be busy and may briefly slow down when pages are needed again. RAMWatch never closes apps. If no process qualifies, it continues monitoring.

The local log at %LOCALAPPDATA%\RamWatch\events.log records startup, 15-minute samples and cleanup attempts. It resets at about 128 KiB. Working set changes include shared pages and are not a measure of system-wide memory savings.

## Startup and removal

Use Windows Settings > Apps > Startup to disable automatic startup. Remove RAMWatch through Settings > Apps > Installed apps. The uninstaller leaves the local activity log in %LOCALAPPDATA%\RamWatch. You can remove that log after uninstalling.

## Build on Windows x64

Install the stable x64 GNU Rust toolchain, MinGW windres and NSIS 3. Run in this directory using PowerShell with windres and makensis on PATH.

~~~powershell
$env:PATH = "$(rustc +stable-gnu --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "x86_64-w64-mingw32-gcc.exe"
cargo +stable-gnu test --locked
cargo +stable-gnu build --release --locked
Copy-Item target\release\ramwatch.exe RAMWatch.exe -Force
makensis setup.nsi
~~~

The installer is written to the parent folder. The working set test trims only its own test process.
