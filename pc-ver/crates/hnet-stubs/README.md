# `hnet` Stub Crates

These minimal stub crates (`hnet-proto`, `hnet-mods`, `hnet`) allow public clones of
C2RS to compile and test cleanly without access to the private
`The-Herbivores-Project/Herbivores-Net` repository.

All runtime entry points (`Host::open`, `Client::connect`, `Discovery::open` /
`Discovery::new`, `Replay::open`, `hash_mod`, `hash_recipe`, `install_hash`, etc.)
return an error containing:

```
multiplayer unavailable in public source build
```

## Using the real `Herbivores-Net` repository locally

Create a gitignored `.cargo/config.toml` at the repository root (or inside `pc-ver/.cargo/config.toml`):

```toml
[patch.crates-io]
hnet = { git = "https://github.com/The-Herbivores-Project/Herbivores-Net", rev = "1e7266788fd6c50288c9390160f23e0590dfabd2" }
hnet-proto = { git = "https://github.com/The-Herbivores-Project/Herbivores-Net", rev = "1e7266788fd6c50288c9390160f23e0590dfabd2" }
hnet-mods = { git = "https://github.com/The-Herbivores-Project/Herbivores-Net", rev = "1e7266788fd6c50288c9390160f23e0590dfabd2" }
```

Both `/.cargo/config.toml` and `/pc-ver/.cargo/config.toml` are listed in `.gitignore`.
Note that because `pc-ver/Cargo.toml` defines `[patch.crates-io]` pointing to these stubs,
Cargo applies `.cargo/config.toml` patches with higher precedence so developers with repo
access automatically build against the real `Herbivores-Net` crates.
