# Desktop bundles

Extract the entire archive into a writable folder. Keep the executables,
`recipes/` and `assets/` (setting previews) together. Start `c2-launcher.exe` on Windows, or `./c2-launcher` on
Linux. Press **+ New**, name the instance, choose your own game folder containing
`HUNTDAT` on its **Base game** page, save, and press **Play**. No game or mod data is included.
Saves and settings use the normal per-user c2rs data directory.

The host tools include the launcher, PC engine, experimental VR engine, cooker,
and 3DS/Wii U builder interfaces. Rust and C++ compilers are not needed to play.
Windows builds use the static MSVC runtime. Linux builds target x86-64 Ubuntu
22.04 or newer (glibc 2.35); install the distribution's ALSA, udev, X11/Wayland,
Vulkan/OpenGL drivers and desktop file picker support. Ubuntu:

```sh
sudo apt install libasound2 libudev1 libx11-6 libxcursor1 libxi6 libxrandr2 libxkbcommon0 libwayland-client0 libegl1 libgl1 libvulkan1 xdg-desktop-portal
```

VR additionally needs an installed OpenXR runtime. Android builds from the PC
launcher need the separately built APK and Android SDK tools.

## 3DS and Wii U

The apps are in the bundle, beside the launcher: `c2-3ds.3dsx`, `c2-3ds.elf`
(only used to make a `.cia`) and `c2-wiiu-perf-probe.rpx`. They hold no game
data. Use **Build > 3DS** or **Build > Wii U** in the launcher: it checks the
game, makes the pack and writes the SD card folder with the app in it. No
compiler, devkitPro or Docker is needed. Do not copy the apps to the console by
hand: without a pack they only say that none was found.

These tools are optional, are not part of the bundle and are your own download.
Put them beside the launcher or in the folder set under **Settings > Tools folder**:

| Tool | For | Without it |
|---|---|---|
| `makerom` ([Project_CTR](https://github.com/3DSGuy/Project_CTR/releases)) and `bannertool` ([3ds-bannertool](https://github.com/carstene1ns/3ds-bannertool/releases)) | A `.cia`, which shows on the 3DS HOME Menu | The `.3dsx` starts from the Homebrew Launcher |
| `wuhbtool` (devkitPro `wut-tools`) | A `.wuhb`, which shows on the Wii U Menu | The launcher makes an `.rpx` for the Homebrew Launcher |

An install's icon is the C2RS logo unless you pick a game's art or your own file.
An `.rpx` has no icon.

The apps are built by the release workflow. What was checked on real consoles is
listed in the release notes.

To update a console, extract the new bundle, build the install again and update from the console
([LAN.md](LAN.md)). The launcher's own update replaces only the launcher, not the apps beside it. If a tools
folder is set, its apps are used before the ones beside the launcher. The launcher says when the app it finds
is not its own version.

`manifest.json` records the build revision and SHA-256 of every packaged file.
Recipes contain credits, download links and hashes; download their content from
the authors and select your own base game. The archive contains no `source/`,
personal instances, game data or mod data.

`THIRD-PARTY-NOTICES.txt` lists the Rust crates inside the executables with their
license texts; `THIRD-PARTY-NOTICES-CONSOLES.txt` does the same for the 3DS and
Wii U apps and the libraries linked into them. `README.md`, the [playing guide](PLAYING.md), the
[recipe format reference](RECIPES.md) and this version's
release notes (`docs/releases/`) are included; links in them to files that are not
in the archive refer to the repository.

What was checked for a release, and what is still pending, is listed under
**Validation** in its release notes. Windows remains experimental.

## Android app

Each release also has `c2rs-vX.Y.Z-arm64.apk`: the launcher and the game for an Android 8 or newer
arm64 phone. It holds no game data. Open the app, then **Get a game from the PC**
([LAN.md](LAN.md)) or copy a game built from your own mobile APK or PC install into the app's
folder ([android-ver/README.md](../android-ver/README.md)). The launcher on the phone lists and plays
instances; it does not build for other devices. Updating needs the same signing key, so install
each release over the last one without uninstalling; the release notes say when a key changes.
The app can also fetch a newer release itself (Settings > Updates > **Check for updates now**), check it
and hand it to Android's installer, which asks you to confirm.
