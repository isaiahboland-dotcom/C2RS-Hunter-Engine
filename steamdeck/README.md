# Steam Deck installer for the launcher

Run the installer in Desktop Mode (Konsole). Download the script, check its SHA-256 against the value below,
then run it:

```sh
curl -fsSLO https://raw.githubusercontent.com/isaiahboland-dotcom/C2RS-Hunter-Engine/main/steamdeck/installscript.sh
echo "b0e098c0aab762944a373fcf091fea324b070a0b877f336f927fc0ad18ec4074  installscript.sh" | sha256sum -c -
bash installscript.sh
```

`sha256sum` must print `installscript.sh: OK`. If it prints `FAILED`, do not run the script.

The script installs the latest [release](https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine/releases/latest):
it downloads the prebuilt Linux bundle (`linux.tar`), checks it against the release's `SHA256SUMS`, and unpacks
it into `~/Games/c2rs/app`. Nothing is compiled, so Rust and the build packages are not needed. To install a
particular release, set `C2RS_VERSION`, for example `C2RS_VERSION=v1.0.0 bash installscript.sh`.

To update an existing install, download and verify the script the same way, then run:

```sh
bash installscript.sh --update
```

It downloads only when a newer release exists. Your instances (the recipe files the launcher makes) are carried
over; if you edited a recipe that the new release also ships, your copy is kept and the release's is saved beside
it as `<name>.toml.release`. `~/Games/c2rs/source/`, `~/Games/c2rs/mods/` and your saves are never touched.

## Updating from an older install

Earlier versions of this script cloned `main` into `~/Games/c2rs/clone` and built it there, and their `--update` ran
`git pull`. That fails with `Not possible to fast-forward` when `main`'s history has been rewritten. Download
the new script and run `bash installscript.sh --update`: it installs the release, copies your instances out of
the old clone, and then offers to delete the clone's build output and, if it holds none of your own files, the
clone itself. Both questions default to no. Your Steam shortcut keeps working, because the launch wrapper
(`~/Games/c2rs/c2rs-launch.sh`) stays at the same path. The old Rust toolchain can be removed with
`rustup self uninstall` if nothing else uses it.

# Notice

Set up your instances in Desktop Mode first, so that your file paths are set correctly. Choosing a folder
does not currently work in Big Picture mode: it opens a pop-up window and can behave erratically. Everything
other than choosing folders works well in Big Picture mode.

For now you will also want to set up a custom controller layout. Smoother controller support on the Steam
Deck is being worked on.

# Performance

Performance varies with the game, map, settings and hardware. Some configurations reach 60 fps on the Steam
Deck, including with mods and longer view distances, but that is not guaranteed.
