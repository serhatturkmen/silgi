<p align="center">
  <img src="assets/silgi-256.png" width="96" alt="Silgi">
</p>

<h1 align="center">Silgi</h1>

<p align="center"><a href="README.md">Türkçe</a> · <b>English</b></p>

<p align="center">
  A lightweight, ad-free, open-source uninstaller for Windows.<br>
  Built with Rust + <a href="https://slint.dev">Slint</a>. A single portable exe, no installation needed.
</p>

<p align="center">
  <img src="docs/ekran-koyu.png" width="760" alt="Silgi screenshot">
</p>

---

*"Silgi" means "eraser" in Turkish.*

## Why?

Most popular uninstallers push paid upgrades, lock features, try to install other software and show frequent pop-ups. Silgi does none of that:

- **No paid tier.** Every feature is available to everyone.
- **No ads, no bundled software.** Nothing extra is offered during setup or updates.
- **No telemetry.** The app does not connect to the internet.
- **No scare tactics.** No "47 problems found on your PC" messages.

## Features

- Lists installed programs (HKLM, HKCU, 32 and 64-bit entries) with icon, size and install date
- Lists and removes Microsoft Store apps
- Search and sort by name, size or date
- Single or **batch uninstall**
- **Silent uninstall** where supported (MSI and `QuietUninstallString`)
- **Leftover scan** after uninstalling: Program Files, ProgramData, AppData folders, Start Menu and desktop shortcuts, registry keys
- **Forced uninstall** for programs with a broken or missing uninstaller
- Optional **system restore point** before uninstalling
- Dark and light theme

## Safety

A wrong deletion can break other programs, so Silgi is careful:

- Nothing is deleted **without your confirmation**. Every leftover is listed and you choose.
- Uncertain matches are marked "Emin değil" (not sure) and are **unchecked by default**.
- Files and folders are not deleted permanently; they are **moved to the Recycle Bin**.
- Registry keys are **backed up as .reg files** to `%LOCALAPPDATA%\Silgi\yedekler` before deletion. Double-click a file to restore it.
- The Windows folder, Program Files root, user profile roots, `Microsoft`, `Common Files` and similar locations and keys are **protected in code** and never deleted.
- If the program is still installed after its uninstaller runs (for example, you cancelled it), no leftover scan is done.

## Download

Download `silgi-vX.Y.Z-portable.exe` from the [Releases](https://github.com/serhatturkmen/silgi/releases/latest) page and run it.

- **Portable:** no installation needed. It is a single exe and also runs from a USB drive.
- Administrator rights are required to uninstall programs.
- Settings and registry backups are kept in `%LOCALAPPDATA%\Silgi`. To remove the app, delete the exe and that folder.

> Windows SmartScreen may warn about unsigned executables. Click "More info > Run anyway". The source code is open, so you can also build it yourself.

The interface is currently in Turkish; an English UI is on the roadmap.

## Building

You need [Rust](https://rustup.rs).

```powershell
git clone https://github.com/serhatturkmen/silgi
cd silgi
cargo build --release
# output: target\release\silgi.exe
```

When built on a non-Windows system, the app opens in **demo mode** with sample data. This is handy for UI work, and nothing is deleted.

Tests:

```bash
cargo test
```

## Project structure

```
src/
  main.rs            UI wiring and the uninstall flow
  model.rs           data types, formatting, matching and safety rules (testable)
  leftovers.rs       file system leftover scan
  settings.rs        settings file
  platform/
    windows.rs       registry, Store, uninstallers, icons, Recycle Bin
    demo.rs          demo data for non-Windows systems
ui/
  app.slint          main window
  widgets.slint      buttons, checkboxes, search box…
  theme.slint        colors and icons
```

## Roadmap

- [ ] "Uninstall with Silgi" in the right-click menu
- [ ] Install monitoring (before/after snapshot comparison)
- [ ] List and remove browser extensions (Chrome, Edge, Firefox)
- [ ] List and remove Windows updates
- [ ] Show program updates via winget
- [ ] Uninstall history
- [ ] English interface

## Contributing

Bug reports and pull requests are welcome. If you change the leftover matching rules, please update the tests in `src/model.rs`.

## License

[MIT](LICENSE). Icons are drawn in the style of [Lucide](https://lucide.dev) (ISC).
