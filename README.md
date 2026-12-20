# RAMWatch

Track RAM usage in the Windows system tray, see the last five minutes of activity, and let RAMWatch trim minimized apps when memory runs low.

<p align="center">
  <a href="https://github.com/hannsraaz/RAM-watch/releases/latest/download/RAMWatch-Setup.exe"><img src="download.svg" width="336" alt="Download the latest RAMWatch installer for Windows x64"></a>
  <br>
  <a href="https://github.com/hannsraaz/RAM-watch/releases/latest">Release notes and SHA-256 checksum</a>
</p>

## Install on Windows x64

1. [Download RAMWatch-Setup.exe](https://github.com/hannsraaz/RAM-watch/releases/latest/download/RAMWatch-Setup.exe). The same installer updates an existing copy.
2. Run the installer and follow the prompts. It installs RAMWatch for your Windows account and adds it to the Start menu. The installer is unsigned, so Windows may show a publisher warning.
3. Leave **Open RAMWatch** selected and click **Finish**. At your next sign-in, RAMWatch will start in the background.

## Screenshots

| Dashboard | System tray menu |
| :---: | :---: |
| <img src="dashboard.png" width="440" alt="RAMWatch dashboard with RAM usage, available memory, a five-minute graph and the automatic cleanup switch"> | <img src="tray.png" width="255" alt="Tray menu with options to pause cleanup, open the dashboard, view the log, open Task Manager or exit"> |

Click the **percentage near the clock** to open the dashboard. If you don't see it, expand **Show hidden icons**. The graph fills in over five minutes and the dashboard follows the Windows light or dark theme.

- **Pause cleanup** by clicking the Automatic cleanup row. Monitoring continues until you exit. Cleanup resumes when you turn it back on or restart RAMWatch.
- **Hide the dashboard** by closing the window or pressing Escape. Use Tab to move between controls and Space or Enter to activate one.
- **Exit RAMWatch** by right-clicking the tray percentage and choosing **Exit RAMWatch**. This menu also opens the activity log and Task Manager.

## Set the cleanup threshold

Drag the **Threshold** slider under **Automatic cleanup** to choose 1% through 99% RAM usage. Use Tab to focus the slider and the arrow keys to change it by one percentage point. Home and End select the minimum and maximum. RAMWatch saves the value when you release the slider or use the keyboard. The default is 90%.

Changing the threshold starts a fresh 30-second wait. The five-minute cooldown still applies. A low threshold can cause frequent cleanup attempts and slow down apps when you return to them. The threshold triggers a cleanup attempt and does not cap RAM use.

## How cleanup works

RAMWatch checks physical memory every five seconds. When less than 10% stays available for 30 seconds, it looks for a [supported process](src/main.rs) using at least 64 MiB of resident memory with all its visible windows minimized for at least two minutes. It skips processes without visible windows, including most browser helpers.

RAMWatch asks Windows to trim the largest qualifying process, then waits at least five minutes before another attempt. It never closes apps. Trimming can temporarily reduce resident memory, but it cannot fix a memory leak. An app may briefly slow down when it needs those pages again.

The local log at `%LOCALAPPDATA%\RamWatch\events.log` records startup, 15-minute samples and cleanup attempts. It resets at about 128 KiB. Working set changes include shared pages, so they can differ from system-wide memory savings.

## Startup and removal

Use **Settings → Apps → Startup** to disable automatic startup. To uninstall, go to **Settings → Apps → Installed apps**, find **RAMWatch** and select **Uninstall**. The uninstaller leaves the local log and your saved threshold in `%LOCALAPPDATA%\RamWatch`.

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

## Publish a release

Push a new stable version tag on the commit you want to ship. For example, for version 1.1.0 run

~~~powershell
git tag -a v1.1.0 -m "RAMWatch 1.1.0"
git push origin v1.1.0
~~~

The [Windows installer workflow](https://github.com/hannsraaz/RAM-watch/actions/workflows/release.yml) tests the tagged code, builds the x64 app and verifies both Windows file versions. It publishes the installer and its SHA-256 checksum to GitHub Releases. The download button follows the latest release.

Use `vMAJOR.MINOR.PATCH` with each number between 0 and 65535 and no leading zeros. The tag supplies the app and installer versions for that build. Branch pushes and prerelease tags do not publish.

For a test build, select **Actions → Windows installer → Run workflow**. This creates a temporary installer artifact with version 0.0.1 and skips publication.
