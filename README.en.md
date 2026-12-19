# Encuadre

[Español](README.md) · **English**

[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4)
![Linux: Wayland and X11](https://img.shields.io/badge/Linux-Wayland%20%C2%B7%20X11-f0c000)
![Made with Rust](https://img.shields.io/badge/made%20with-Rust-b7410e)
![No telemetry](https://img.shields.io/badge/telemetry-none-2ea44f)

**Screenshots for Windows and Linux: pick an area, annotate it, hide what's private, and copy it.**
Free, very lightweight, and **with no telemetry**. An open-source alternative to Lightshot.

![Encuadre: a selection with numbered arrows, a highlight and a censored value](docs/img/encuadre.png)

> [!IMPORTANT]
> **Encuadre has no telemetry.** It sends no statistics, no crash reports, no
> "update checks" and no machine identifiers. It shows no ads and asks for no
> account. Unless you sign in with Google, **it never connects to the internet**.
> [More details below](#privacy-no-telemetry).

## Why Encuadre?

- **Your screenshots are yours.** They stay on your computer. If you want them in the cloud, they go to **your own Google Drive**, not to another company's server. Nothing is published unless you click "Share link".
- **Truly lightweight.** On Windows, a single `.exe` of about **700 KB** that uses about **8 MB of memory** while waiting in the tray; on Linux, a single executable of about 5 MB that only runs while you take a screenshot. No .NET, Java or any other runtime to install.
- **The same on Windows and Linux.** Same tools, same shortcuts and the same drawing, pixel for pixel.
- **Made for explaining things.** **Numbered arrows** (1, 2, 3…) with a caption per step work well for tutorials, tech support and bug reports. Captions appear next to each number or in a legend.
- **Protect data in one click.** **Censor** pixelates passwords, emails or card numbers before you share. The pixelation is applied to the image itself, so nothing recoverable is left "underneath".
- **Free forever.** GPL-3.0 license: you can use, study, modify and share it. Nobody can turn it into a closed version.

### Comparison with Lightshot

Only public, verifiable facts are compared, each with its source.

| | Lightshot | **Encuadre** |
| --- | --- | --- |
| Source code | Closed | **Open (GPL-3.0)** |
| Telemetry and ads | Its website and gallery show ads and share automatically collected data with advertisers [¹](#sources) | **None.** No ads, no tracking |
| When you share a screenshot | It is uploaded to `prnt.sc`, where **every image is public** and never fully hidden [¹](#sources). Its short links can be guessed [²](#sources) | It is uploaded to **your Google Drive**. The link carries a long random identifier, and you can delete the file or revoke access at any time |
| Account required | No | No (Google only if you want Drive) |
| Numbered arrows with captions | No [³](#sources) | **Yes** |
| Censor (pixelate) | No [³](#sources) | **Yes** |

## What you can do

Press **Print Screen** and drag to choose the area. You can then move it or resize it from the edges, and **Ctrl+A** selects the whole screen.

- **Draw:** pen, line, arrow, rectangle, **highlighter** (highlights without covering the text) and text. Hold **Shift** to snap lines to 45° and make rectangles square.
- **Explain:** numbered arrows with captions that you can move and edit.
- **Protect:** censor (pixelate) any area.
- **Customize:** 10 colors (or any color via "More colors…") and 3 stroke widths. The mouse wheel also changes the width.
- **Fix:** undo and redo everything (Ctrl+Z / Ctrl+Y).
- **Finish:** copy (Ctrl+C or double click), save (Ctrl+S), save as (Ctrl+Shift+S), print (Ctrl+P, on Windows) or share a Drive link (Ctrl+D, on Windows).

Hover over any button to see its name and shortcut. The full list is in [docs/USO.md](docs/USO.md) (in Spanish).

| What gets copied (captions next to each number) | With the "legend" option |
| --- | --- |
| ![Final image with numbered steps](docs/img/resultado.png) | ![Final image with captions in a legend](docs/img/leyenda.png) |

## Privacy: no telemetry

Encuadre does not "phone home". You can check it in the code:

- **Without Google Drive** (the default): it makes **no** network connections.
- **With Google Drive** (if you sign in): it only talks to Google's servers (`accounts.google.com`, `oauth2.googleapis.com` and `www.googleapis.com`) to sign in and upload **the screenshots you copy, save or share**. All network code lives in [`src/nube/`](src/nube).
- It requests the minimum Drive permission (`drive.file`), which **only lets it see the files it creates itself**, not the rest of your Drive.
- Your Google password never goes through Encuadre: you sign in from your browser. The token is stored **encrypted** for your Windows user (DPAPI), and "Sign out of Google" deletes and revokes it.
- **On Linux** it makes no network connections at all (Drive isn't available there yet). It only talks to your desktop, locally over D-Bus, to request the screenshot, the "Save as" dialog and notifications.
- What it stores on your computer: your screenshots (in `Pictures/Encuadre`) and a local log (`registro.log`) that **is never sent anywhere**, in `%APPDATA%\EncuadreRs` (Windows) or `~/.local/share/encuadre` (Linux).

A simple test: block `encuadre.exe` in Windows Firewall. Everything keeps working except Drive.

## Download and use

### Windows

1. Download **`Encuadre-<version>-instalador-windows-x64.exe`** (the installer) from the [latest release](https://github.com/ronanvbc/encuadre/releases/latest) (64-bit Windows 10 or 11).
2. Run it. No administrator rights needed. When it finishes, Encuadre opens: an icon appears in the tray and you can press **Print Screen**.
3. It starts automatically every time you turn on the computer (you can untick this during setup). It's in the Start menu and can be uninstalled from **Settings → Apps**.

**To update**, download the new version's installer and run it: it closes Encuadre if it's open, replaces the previous version (including the old 0.2.0, written in C#) and keeps your choices. Encuadre doesn't check for updates by itself, because that would mean connecting to the internet without you asking.

Rather not install anything? Download **`Encuadre-<version>-portable-windows-x64.exe`**: it runs as is, from any folder, but doesn't start with Windows or appear in the Start menu.

> [!NOTE]
> **Why does Windows say it "isn't safe"?** The executable isn't digitally signed yet, and Windows SmartScreen
> warns about every unsigned program that few people have downloaded so far ("Unknown publisher"). It doesn't
> mean it contains a virus. Click **More info → Run anyway**. We are applying for a free code signing
> certificate for open-source projects.
>
> To check the file is exactly the published one, compare its hash with `SHA256SUMS.txt` from the same
> release: `Get-FileHash .\Encuadre-0.1.3-instalador-windows-x64.exe` in PowerShell. Every release is also built in
> [GitHub Actions](https://github.com/ronanvbc/encuadre/actions), in public. Or build it yourself from source
> ([docs/DESARROLLO.md](docs/DESARROLLO.md)).

**Options** (right-click the tray icon → **Opciones…**): your Google account, the keys (**Print Screen** to capture an area and **Shift+Print Screen** to save the whole screen), the screenshots folder and whether Encuadre starts with the computer. Updating from the old 0.2.0 keeps your keys and folder.

**Google Drive:** in Options, click **Iniciar sesión con Google…** (sign in), pick your account in the browser and you're done. From then on every screenshot you copy or save is also stored in your Drive ("Encuadre" folder), and **Share link** (Ctrl+D) copies a link you can send to anyone. Encuadre can only see the files it creates in your Drive. Details: [docs/GOOGLE-DRIVE.md](docs/GOOGLE-DRIVE.md).

### Linux

Works on Wayland and X11 (GNOME, KDE Plasma and others), on 64-bit distributions with glibc 2.35 or later:
Ubuntu 22.04, Debian 12, Fedora 36, Linux Mint 21 or newer.

```sh
tar xzf Encuadre-<version>-linux-x64.tar.gz
cd Encuadre-<version>-linux-x64
./instalar.sh
```

No `sudo` needed: it installs for your user only (in `~/.local`) and shows up in the applications menu. On GNOME,
`instalar.sh` also creates the keyboard shortcut and asks whether to use **Print Screen** (GNOME's own screenshot
tool then moves to Shift+Print Screen). On other desktops, create a shortcut that runs `~/.local/bin/encuadre`.
To uninstall: `./instalar.sh --quitar`.

Differences from Windows:

- It doesn't stay in the background: the shortcut opens Encuadre, you take the screenshot and it closes. So there
  is no tray icon.
- The screenshot is requested from the desktop (the "portal", as GNOME and KDE apps do). The first time, your
  desktop may ask whether Encuadre is allowed to take screenshots.
- **Print**, **More colors…** and Google Drive aren't available yet: they are hidden instead of failing.

## How it's built

Written in Rust, with no UI framework. Everything you see (the selection, the toolbars, the annotations and the steps dialog) is drawn with anti-aliasing in pure Rust, the same way on both systems. So what you see on screen is exactly the image that gets copied, and it is tested pixel by pixel (more than 90 automated tests).

- **Windows:** the native API ([`windows-rs`](https://github.com/microsoft/windows-rs)) and `png`. HTTPS, encryption and SHA-256 are provided by Windows.
- **Linux:** `winit` and `softbuffer` for the windows (Wayland and X11), `zbus` to talk to the desktop, `arboard` for the clipboard and `ttf-parser` to use the system font.

| Document (in Spanish) | Contents |
| --- | --- |
| [docs/USO.md](docs/USO.md) | All tools, actions and shortcuts |
| [docs/DESARROLLO.md](docs/DESARROLLO.md) | Building, testing and code structure |
| [docs/GOOGLE-DRIVE.md](docs/GOOGLE-DRIVE.md) | How Drive works and how to register the app with Google |

## Coming soon

- The interface in English too.
- On Linux: printing, Google Drive and a Flatpak package.
- Automatically detect and censor emails and card numbers.

## Contributing and security

Ideas and bug reports are welcome in [Issues](https://github.com/ronanvbc/encuadre/issues). To contribute code, read [CONTRIBUTING.md](CONTRIBUTING.md). If you find a security problem, report it privately as described in [SECURITY.md](SECURITY.md).

If Encuadre is useful to you, **give it a star ⭐**: it's the only way to know it's being used, because there is no telemetry.

## License

Copyright (c) 2026 Ronald Rodriguez O.

Encuadre is free software: you can redistribute it and modify it under the terms of the [GNU General Public License v3.0](LICENSE) or, at your option, any later version published by the Free Software Foundation. It is distributed in the hope that it will be useful, but **without any warranty**.

### Sources

1. Lightshot (Skillbrains) privacy policy, retrieved December 2026: <https://app.prntscr.com/privacy.html>. It states that every uploaded image is public and that automatically collected data is provided to third-party advertisers.
2. WIRED, "The Lightshot screenshot app is a privacy nightmare" (February 9, 2021): <https://www.wired.com/story/lightshot-chrome-screenshot-app>.
3. Sleekshot comparison, "Best Screenshot Tool for Windows 11 & 10" (2026), feature table listing Lightshot as "Blur / pixelate: No" and "Step numbers: No": <https://sleekshot.app/en/blog/best-screenshot-apps-windows>. Lightshot's official website mentions neither tool.

*Lightshot is a trademark of its respective owners. Encuadre is not affiliated with them.*
