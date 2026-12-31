#!/usr/bin/env bash
# installscript.sh — C2RS Hunter Engine: Steam Deck installer
#
# Repo: https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine
#
# What it does (every step is idempotent — safe to re-run, e.g. after a SteamOS update):
#   1. Finds the latest GitHub release (or the tag in C2RS_VERSION)
#   2. Downloads its prebuilt Linux bundle (linux.tar), checks it against the
#      release's SHA256SUMS, and checks the executables against the bundle's
#      own manifest.json. No Rust toolchain, no compiler, no git history.
#   3. Checks that the system libraries the game needs (ALSA, libudev) are
#      really there. SteamOS-specific breakage is repaired automatically:
#      stale pacman locks, the stale-database state where pacman says
#      "up to date" while the files are gone, and unowned base-image files
#      blocking installs ("exists in filesystem" — retried with --overwrite
#      limited to the exact conflicting paths). pacman only runs if a library
#      is actually missing; the read-only root is re-enabled afterwards.
#   4. Installs the bundle into ~/Games/c2rs/app (staged, then swapped in).
#      Your own instances and edited recipes in the old install are carried
#      over; nothing in source/ or mods/ is touched.
#   5. Migrates an old git-clone install (~/Games/c2rs/clone): copies your
#      instances out of it, then offers to remove the old build output.
#   6. Prepares ~/Games/c2rs/source/ (drop your Carnivores 2 / Ice Age files here)
#      and ~/Games/c2rs/mods/ (add-ons)
#   7. Writes the launch wrapper ~/Games/c2rs/c2rs-launch.sh and a Desktop Mode
#      application entry, and offers to add it to Steam
#
# Run it in Desktop Mode (Konsole):
#   curl -fsSLO <script URL>      then check its SHA-256 against steamdeck/README.md
#   bash installscript.sh
#
# Update later (same script; it downloads nothing if the latest release is installed):
#   bash installscript.sh --update   (download and verify the script first, as above)
#
# Environment overrides:
#   INSTALL_ROOT=/some/path   install somewhere else (default ~/Games/c2rs — no spaces!)
#   C2RS_VERSION=v1.0.0       install this release tag instead of the latest
#   FORCE=1                   reinstall even if that release is already installed
#
set -Eeuo pipefail

REPO="isaiahboland-dotcom/C2RS-Hunter-Engine"
RELEASES_URL="https://github.com/$REPO/releases"
API_URL="https://api.github.com/repos/$REPO/releases/latest"
PROTO="=https"
if [ -n "${C2RS_RELEASES_URL:-}" ]; then   # for testing only: a local copy of a release
  RELEASES_URL="$C2RS_RELEASES_URL"
  API_URL="${C2RS_API_URL:-$C2RS_RELEASES_URL/latest.json}"
  PROTO="=https,file"
fi
SCRIPT_URL="https://raw.githubusercontent.com/$REPO/main/steamdeck/installscript.sh"
BUNDLE="linux.tar"
SUMS="SHA256SUMS"
INSTALL_ROOT="${INSTALL_ROOT:-$HOME/Games/c2rs}"
FORCE="${FORCE:-${FORCE_BUILD:-0}}"
MIN_GLIBC="2.35"   # the release bundles target Ubuntu 22.04 (docs/BUNDLE.md)

# ---------- helpers ----------
ask() {  # ask <question> [default y|n] -> prints the answer
  local q="$1" d="${2:-n}" a=""
  if [ -t 0 ]; then
    read -r -p "$q [$d] " a || true
  elif [ -e /dev/tty ]; then      # stdin is not a terminal (piped): ask on the tty
    printf '%s [%s] ' "$q" "$d" >&2
    { read -r a < /dev/tty; } 2>/dev/null || echo >&2
  fi                              # no tty at all: fall back to the default
  echo "${a:-$d}"
}
die() { printf '\nERROR: %s\n' "$*" >&2; exit 1; }
oneline() { tr '\n' ' ' <<< "$1" | sed 's/ *$//'; }
trap 'die "command failed at line $LINENO: $BASH_COMMAND"' ERR

# ---------- read-only root ----------
# SteamOS's root is unlocked only around a pacman step. The EXIT trap locks it
# again however the script ends there: an error, Ctrl-C or a closed terminal.
ROOT_UNLOCKED=0
unlock_root() {
  command -v steamos-readonly >/dev/null || return 0
  ROOT_UNLOCKED=1   # set first: an interrupted "disable" may have taken effect
  sudo steamos-readonly disable
}
lock_root() {
  [ "$ROOT_UNLOCKED" = 1 ] || return 0
  if sudo steamos-readonly enable; then
    ROOT_UNLOCKED=0
  else
    echo "WARN: the read-only root is still disabled. Run: sudo steamos-readonly enable" >&2
  fi
}
cleanup() {
  lock_root
  # an interrupted run leaves only its own staging/download folders behind
  if [ -n "${STAGE:-}" ]; then rm -rf "$STAGE"; fi
  if [ -n "${DL_DIR:-}" ]; then rm -rf "$DL_DIR"; fi
  return 0
}
trap cleanup EXIT

# ---------- pacman helpers (lock + conflict auto-recovery) ----------
PACMAN_DB_LCK="/var/lib/pacman/db.lck"

# Remove a stale pacman database lock (left behind by an interrupted run) or
# wait for a live pacman to finish; otherwise every pacman call fails with
# "unable to lock database".
pacman_lock_ok() {
  [ -e "$PACMAN_DB_LCK" ] || return 0
  if command -v pgrep >/dev/null 2>&1 && pgrep -x pacman >/dev/null 2>&1; then
    echo "Another pacman is running; waiting for it to release the database lock ..."
    local _
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      sleep 6
      [ -e "$PACMAN_DB_LCK" ] || return 0
    done
    echo "ERROR: pacman is still holding $PACMAN_DB_LCK after 60s." >&2
    return 1
  fi
  echo "Removing stale pacman database lock ($PACMAN_DB_LCK) ..."
  sudo rm -f "$PACMAN_DB_LCK"
}

# pacman -Sy --needed with automatic recovery for SteamOS-specific failures.
# If untracked leftover files from the SteamOS base image block the install
# ("exists in filesystem" WITHOUT an owning package), retry once with
# --overwrite limited to exactly those paths. Conflicts with files owned by
# another installed package are never overwritten. Returns pacman's exit code.
pacman_install() {  # pacman_install <pkg> [<pkg> ...]
  local tmp rc p conflicts ow=()
  pacman_lock_ok || return 1
  tmp=$(mktemp)
  rc=0
  # shellcheck disable=SC2024  # the log is the user's own temp file, not root's
  sudo pacman -Sy --needed --noconfirm "$@" >"$tmp" 2>&1 || rc=$?
  if [ "$rc" = 0 ]; then
    tr '\r' '\n' <"$tmp" | grep -vE '^[^A-Za-z]*$' || true
    rm -f "$tmp"; return 0
  fi
  # collect UNOWNED conflicting paths; lines naming an owner are skipped
  conflicts=$(sed -n '/exists in filesystem/{/owned by/b;/in local package/b;s/^[^:]*: \(\/[^ ]*\) exists in filesystem.*/\1/p;}' "$tmp" | sort -u)
  if [ -n "$conflicts" ]; then
    echo "Untracked SteamOS base-image files blocked the install; retrying with --overwrite for exactly those paths:" >&2
    printf '  %s\n' "$conflicts" >&2
    while IFS= read -r p; do ow+=(--overwrite "$p"); done <<< "$conflicts"
    rc=0
    # shellcheck disable=SC2024
    sudo pacman -Sy --needed --noconfirm "${ow[@]}" "$@" >"$tmp" 2>&1 || rc=$?
    if [ "$rc" = 0 ]; then
      tr '\r' '\n' <"$tmp" | grep -vE '^[^A-Za-z]*$' || true
      rm -f "$tmp"; return 0
    fi
  fi
  tr '\r' '\n' <"$tmp" | grep -vE '^[^A-Za-z]*$' >&2 || true
  rm -f "$tmp"
  return "$rc"
}

# ---------- release helpers ----------
# The tag of the latest release: from the redirect of /releases/latest (no
# API token or rate limit), else from the GitHub API's JSON (no parser needed:
# "tag_name" is on a line of its own).
latest_tag() {
  local url tag
  url=$(curl --proto "$PROTO" -fsSLI -o /dev/null -w '%{url_effective}' "$RELEASES_URL/latest" 2>/dev/null) || url=""
  case "$url" in
    */tag/*) printf '%s\n' "${url##*/tag/}"; return 0 ;;
  esac
  tag=$(curl --proto "$PROTO" -fsSL "$API_URL" | tr ',' '\n' \
    | sed -n 's/^[[:space:]{]*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' | head -1) || return 1
  [ -n "$tag" ] || return 1
  printf '%s\n' "$tag"
}
valid_tag() { [[ "$1" =~ ^v[0-9][0-9A-Za-z.+-]*$ ]]; }

# Print "sha256  path" for every file in a bundle's manifest.json. The file is
# generated by the release workflow (one '"path": "hash",' pair per line), so
# no JSON parser is needed.
manifest_sums() {  # manifest_sums <manifest.json>
  sed -n 's/^[[:space:]]*"\([^"]*\)":[[:space:]]*"\([0-9a-f]\{64\}\)",\{0,1\}[[:space:]]*$/\2  \1/p' "$1"
}

# Is <dir>/<rel> exactly as shipped? For an installed release: its hash is in
# that release's manifest.json. For an old git clone: tracked and unchanged.
is_stock() {  # is_stock <dir> <rel>
  local dir="$1" rel="$2" want have
  if [ -f "$dir/manifest.json" ]; then
    want=$(manifest_sums "$dir/manifest.json" | awk -v p="$rel" '$2 == p {print $1; exit}')
    [ -n "$want" ] || return 1
    have=$(sha256sum "$dir/$rel" | awk '{print $1}')
    [ "$want" = "$have" ]
  elif [ -d "$dir/.git" ] && command -v git >/dev/null; then
    git -C "$dir" ls-files --error-unmatch -- "$rel" >/dev/null 2>&1 || return 1
    git -C "$dir" diff --quiet HEAD -- "$rel" 2>/dev/null
  else
    return 1
  fi
}

# Copy the player's own files from <old>/recipes into <new>/recipes: instances
# they made, base lists they changed, edits to shipped recipes. Stock files are
# left to the new release. If the new release ships a file the player edited,
# the player's copy wins and the release's is kept beside it as <name>.release
# (not .toml, so the launcher does not list it as a second instance).
CARRIED=0
carry_recipes() {  # carry_recipes <old dir> <new dir>
  local old="$1" new="$2" f rel
  [ -d "$old/recipes" ] || return 0
  while IFS= read -r -d '' f; do
    rel="${f#"$old"/}"
    case "$rel" in *.release) continue ;; esac   # our own copies, made afresh below
    if is_stock "$old" "$rel"; then continue; fi
    if [ -f "$new/$rel" ]; then
      if cmp -s "$f" "$new/$rel"; then continue; fi
      mv "$new/$rel" "$new/$rel.release"
      echo "  kept your $rel (the release's version is beside it as $rel.release)"
    else
      echo "  kept your $rel"
    fi
    mkdir -p "$(dirname "$new/$rel")"
    cp -p "$f" "$new/$rel"
    CARRIED=$((CARRIED + 1))
  done < <(find "$old/recipes" -type f -print0)
}

# Libraries the binaries need that the loader can't find (ldd "not found").
missing_libs() {  # missing_libs <binary> ...
  { ldd "$@" 2>/dev/null || true; } | awk '/not found/ {print $1}' | sort -u
}

# ---------- paths ----------
case "$INSTALL_ROOT" in /*) ;; *) INSTALL_ROOT="$PWD/$INSTALL_ROOT" ;; esac   # absolutize
case "$INSTALL_ROOT" in *[[:space:]]*) die "INSTALL_ROOT must not contain spaces: $INSTALL_ROOT" ;; esac
INSTALL_ROOT="${INSTALL_ROOT%/}"
APP_DIR="$INSTALL_ROOT/app"
CLONE_DIR="$INSTALL_ROOT/clone"          # old installs: git clone of main + cargo build
GAME_DIR="$INSTALL_ROOT/source"
MODS_DIR="$INSTALL_ROOT/mods"
WRAPPER="$INSTALL_ROOT/c2rs-launch.sh"
ICON="$INSTALL_ROOT/c2rs-icon.png"
DESKTOP_FILE="$HOME/.local/share/applications/c2rs.desktop"
STAMP="$APP_DIR/.c2rs-release"           # the installed tag

MODE=install
case "${1:-}" in
  "") ;;
  --update) MODE=update ;;
  -h|--help) sed -n '2,38p' "$0"; exit 0 ;;
  *) die "unknown option: $1 (use --update, or no option)" ;;
esac

# ---------- 0. preflight ----------
[ "$(uname -m)" = "x86_64" ] || die "This installer targets x86_64 (Steam Deck / PC)."
for tool in curl tar sha256sum ldd; do
  command -v "$tool" >/dev/null || die "'$tool' is missing — it ships with SteamOS; install it and re-run."
done

if [ "$MODE" = update ] && [ ! -d "$APP_DIR" ] && [ ! -d "$CLONE_DIR" ]; then
  die "Nothing installed at $INSTALL_ROOT yet — run the installer once without --update first."
fi

if ! grep -qi 'steam' /etc/os-release 2>/dev/null; then
  [ "$(ask "This doesn't look like SteamOS. Continue anyway?" n)" = y ] || die "aborted"
fi

glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null | awk '{print $2}' || true)
if [ -n "$glibc" ] && [ "$(printf '%s\n%s\n' "$MIN_GLIBC" "$glibc" | sort -V | head -1)" != "$MIN_GLIBC" ]; then
  die "the release needs glibc $MIN_GLIBC or newer; this system has $glibc. Update SteamOS and re-run."
fi

mkdir -p "$INSTALL_ROOT" "$GAME_DIR" "$MODS_DIR"

free_kb=$(df -Pk "$INSTALL_ROOT" 2>/dev/null | awk 'NR==2 {print $4}' || true)
if [ "${free_kb:-99999999}" -lt 1000000 ]; then
  [ "$(ask "Less than 1 GB free — the download and its unpacked copy need about 600 MB. Continue?" n)" = y ] || die "aborted"
fi

# ---------- 1. which release ----------
if [ -n "${C2RS_VERSION:-}" ]; then
  tag="$C2RS_VERSION"
else
  echo "Looking up the latest release ..."
  tag=$(latest_tag) || die "couldn't reach GitHub to find the latest release — check the connection and re-run."
fi
valid_tag "$tag" || die "unexpected release tag '$tag' — set C2RS_VERSION=vX.Y.Z to choose one."

installed=""
if [ -f "$STAMP" ]; then installed=$(cat "$STAMP"); fi
need_download=1
if [ "$installed" = "$tag" ] && [ "$FORCE" != 1 ] && [ -x "$APP_DIR/c2-launcher" ]; then
  echo "C2RS $tag is already installed in $APP_DIR (set FORCE=1 to reinstall)."
  need_download=0
fi

STAGE=""
DL_DIR=""
if [ "$need_download" = 1 ]; then
  # ---------- 2. download + verify ----------
  DL_DIR=$(mktemp -d "$INSTALL_ROOT/.download.XXXXXX")
  echo "Downloading C2RS $tag ($BUNDLE, about 250 MB) ..."
  curl --proto "$PROTO" -fsSL --retry 3 -o "$DL_DIR/$SUMS" "$RELEASES_URL/download/$tag/$SUMS" \
    || die "couldn't download $SUMS for $tag."
  curl --proto "$PROTO" -fL --progress-bar --retry 3 -o "$DL_DIR/$BUNDLE" "$RELEASES_URL/download/$tag/$BUNDLE" \
    || die "couldn't download $BUNDLE for $tag — does that release have a Linux bundle?"
  want=$(awk -v f="$BUNDLE" '$2 == f || $2 == "*" f {print $1; exit}' "$DL_DIR/$SUMS")
  [ -n "$want" ] || die "$SUMS for $tag has no entry for $BUNDLE."
  have=$(sha256sum "$DL_DIR/$BUNDLE" | awk '{print $1}')
  [ "$want" = "$have" ] || die "$BUNDLE does not match $SUMS (expected $want, got $have). Nothing was changed; re-run to download again."
  echo "Checksum OK."

  # refuse archives that would write outside the staging folder
  if tar -tf "$DL_DIR/$BUNDLE" | grep -qE '^/|(^|/)\.\.(/|$)'; then
    die "$BUNDLE contains unsafe paths — not installing it."
  fi

  STAGE=$(mktemp -d "$INSTALL_ROOT/.app-new.XXXXXX")
  tar -xf "$DL_DIR/$BUNDLE" -C "$STAGE" --no-same-owner
  if [ ! -x "$STAGE/c2-launcher" ] || [ ! -x "$STAGE/c2-pc" ]; then
    die "$BUNDLE has no c2-launcher / c2-pc — unexpected layout."
  fi
  if [ -f "$STAGE/manifest.json" ]; then
    ( cd "$STAGE" && manifest_sums manifest.json | grep -E '  (c2-launcher|c2-pc|c2-cook)$' | sha256sum -c --quiet - ) \
      || die "the unpacked executables don't match the bundle's manifest.json."
  fi
  rm -rf "$DL_DIR"; DL_DIR=""
fi

# ---------- 3. system libraries (SteamOS stale-DB repair) ----------
# SteamOS updates reset /usr while pacman's database (in /var) survives, so
# pacman can claim alsa-lib / systemd-libs are installed while the files are
# gone. Check what the loader actually finds; only then touch pacman: drop
# ONLY the stale database entries (pacman -R --dbonly touches no files) and
# reinstall for real.
CHECK_DIR="${STAGE:-$APP_DIR}"
missing=$(missing_libs "$CHECK_DIR/c2-pc" "$CHECK_DIR/c2-launcher")
if [ -n "$missing" ]; then
  repair_list=()
  if grep -q '^libasound' <<< "$missing"; then repair_list+=(alsa-lib); fi
  if grep -q '^libudev' <<< "$missing"; then repair_list+=(systemd-libs); fi
  other=$(grep -vE '^(libasound|libudev)' <<< "$missing" || true)
  [ -z "$other" ] || die "the game needs libraries this system doesn't have: $(oneline "$other"). Update SteamOS and re-run."
  echo "The game can't find: $(oneline "$missing")"
  echo "(A SteamOS update can wipe these files while pacman's database still says"
  echo " 'installed', so 'reinstalling' reports 'up to date -- skipping' forever.)"
  [ "$(ask "Reinstall ${repair_list[*]} via pacman? (SteamOS: this disables the read-only root, then re-enables it.)" y)" = y ] \
    || die "missing libraries: $(oneline "$missing")"
  pacman_lock_ok || die "pacman database is locked by another process — wait a minute and re-run."
  unlock_root
  for p in "${repair_list[@]}"; do
    sudo pacman -Rdd --dbonly --noconfirm "$p" >/dev/null 2>&1 || true   # stale DB entry only, no files touched
  done
  if ! pacman_install "${repair_list[@]}"; then
    lock_root
    echo >&2 "pacman failed. If it complains about keys/signatures, try:"
    echo >&2 "    sudo pacman-key --init && sudo pacman-key --populate"
    die "reinstall of ${repair_list[*]} failed — run it manually to see why:
    sudo pacman -Sy --needed ${repair_list[*]}
If it reports 'exists in filesystem', retry with --overwrite '/usr/lib/lib*'."
  fi
  lock_root
  missing=$(missing_libs "$CHECK_DIR/c2-pc" "$CHECK_DIR/c2-launcher")
  [ -z "$missing" ] || die "still missing after the repair: $(oneline "$missing"). Run these and report the output:
    ldd $CHECK_DIR/c2-pc
    pacman -Qkk alsa-lib systemd-libs"
  echo "Repaired — the game's libraries are findable again."
fi

# ---------- 4. install: carry over the player's recipes, then swap ----------
# Instances are recipe files in the launcher's recipes/ folder, beside it.
if [ -n "$STAGE" ]; then
  if [ -d "$APP_DIR" ]; then
    echo "Keeping your instances from the installed release ..."
    carry_recipes "$APP_DIR" "$STAGE"
  elif [ -d "$CLONE_DIR" ]; then
    echo "Copying your instances out of the old source install ($CLONE_DIR) ..."
    carry_recipes "$CLONE_DIR" "$STAGE"
  fi
  printf '%s\n' "$tag" > "$STAGE/.c2rs-release"
  if [ -d "$APP_DIR" ]; then
    rm -rf "${APP_DIR:?}.old"
    mv "$APP_DIR" "$APP_DIR.old"
  fi
  mv "$STAGE" "$APP_DIR"; STAGE=""
  rm -rf "${APP_DIR:?}.old"
  echo "Installed C2RS $tag${installed:+ (was $installed)}."
  if [ "$CARRIED" != 0 ]; then echo "Kept $CARRIED of your own recipe file(s)."; fi
fi

# icon (not in the bundle; best effort, from the same tag)
if [ ! -s "$ICON" ] || [ "$need_download" = 1 ]; then
  if [ ! -s "$ICON" ] && [ -f "$CLONE_DIR/pc-ver/crates/c2-launcher/assets/logo-icon.png" ]; then
    cp "$CLONE_DIR/pc-ver/crates/c2-launcher/assets/logo-icon.png" "$ICON"
  fi
  if curl --proto '=https' -fsSL -o "$ICON.tmp" \
      "https://raw.githubusercontent.com/$REPO/$tag/pc-ver/crates/c2-launcher/assets/logo-icon.png"; then
    mv "$ICON.tmp" "$ICON"
  else
    rm -f "$ICON.tmp"
  fi
fi

# ---------- 5. old git-clone install ----------
# Earlier versions of this script cloned main and built it with cargo, and
# updated with 'git pull' (which breaks whenever main's history is rewritten).
# That clone is no longer used. Your instances were copied out above; the
# clone itself is only removed if you say so.
if [ -d "$CLONE_DIR" ]; then
  echo
  echo "The old source install in $CLONE_DIR is no longer used."
  if [ -d "$CLONE_DIR/pc-ver/target" ]; then
    size=$(du -sh "$CLONE_DIR/pc-ver/target" 2>/dev/null | awk '{print $1}' || true)
    if [ "$(ask "Delete its build output ($CLONE_DIR/pc-ver/target, ${size:-?})? It is only compiled files." n)" = y ]; then
      rm -rf "${CLONE_DIR:?}/pc-ver/target"
      echo "Deleted the old build output."
    fi
  fi
  # anything in the clone that isn't stock, besides build output and the
  # recipes already copied: never offer to delete the clone if there is any
  extra=""
  if [ -d "$CLONE_DIR/.git" ] && command -v git >/dev/null; then
    extra=$(git -C "$CLONE_DIR" status --porcelain --untracked-files=all --ignored 2>/dev/null \
      | awk '{print $NF}' | grep -vE '^([^/]+/)?target/|^recipes/' | head -20 || true)
  else
    extra="(not a git repository, so I can't tell which files are yours)"
  fi
  if [ -z "$extra" ]; then
    if [ "$(ask "It holds none of your own files. Delete the whole old clone ($CLONE_DIR)?" n)" = y ]; then
      rm -rf "${CLONE_DIR:?}"
      echo "Deleted the old clone."
    fi
  else
    echo "It still holds files that may be yours, so it was left in place:"
    while IFS= read -r f; do printf '    %s\n' "$f"; done <<< "$extra"
    echo "Move anything you want to keep, then delete $CLONE_DIR yourself."
  fi
  echo "The Rust toolchain from the old install (~/.rustup, ~/.cargo) isn't needed any more either;"
  echo "remove it with 'rustup self uninstall' if nothing else of yours uses it."
fi

# ---------- 6. game folder hint (don't fail if empty) ----------
if [ ! -d "$GAME_DIR/HUNTDAT" ]; then
  cat <<EOF

Heads-up: $GAME_DIR has no HUNTDAT/ folder yet.
Copy your own Carnivores 2 (or Carnivores: Ice Age) install into it — the
folder that contains HUNTDAT/ — then launch the app, make a New instance
and choose this folder on its Base game page:
    $GAME_DIR
Mods go in:
    $MODS_DIR/   (folders or .zip; extract .rar/.7z first)

EOF
fi

# ---------- 7. wrapper + desktop entry ----------
# Steam shortcuts start with a minimal environment, so the wrapper cds into
# the app folder first: c2-launcher finds c2-pc, c2-cook and recipes/ beside
# itself. The wrapper's path is the same as in older installs, so existing
# Steam shortcuts keep working.
cat > "$WRAPPER" <<EOF
#!/usr/bin/env bash
set -e
cd "$APP_DIR"
exec ./c2-launcher "\$@"

# In the launcher:
#   Settings        -> add $MODS_DIR as a mod and add-on folder
#   New instance    -> Base game page: choose $GAME_DIR (the folder containing HUNTDAT/)
#                      Add-ons page: add folders from $MODS_DIR, reorder; Save and exit
#   Instance box    -> Play
# Instances are kept in $APP_DIR/recipes/ (carried over on update); saves are
# under ~/.local/share/c2rs/ (survives SteamOS updates).
EOF
chmod +x "$WRAPPER"

mkdir -p "$(dirname "$DESKTOP_FILE")"
cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=C2RS Hunter Engine
Comment=Fan-made Rust rewrite of Carnivores 2 — GUI launcher for mods + play
Exec=$WRAPPER
Path=$APP_DIR
Icon=$ICON
Terminal=false
Categories=Game;
EOF
if command -v update-desktop-database >/dev/null; then
  update-desktop-database "$(dirname "$DESKTOP_FILE")" || true
fi

# One-click path to Gaming Mode on a first install (SteamOS ships this helper).
# An older install's shortcut already points at the same wrapper.
if [ -z "$installed" ] && [ ! -d "$CLONE_DIR" ] && command -v steamos-add-to-steam >/dev/null; then
  if [ "$(ask 'Add it to Steam now (shows up as a non-Steam game)?' y)" = y ]; then
    steamos-add-to-steam "$DESKTOP_FILE" || echo "WARN: couldn't add to Steam — add it manually (see step 2 below)." >&2
  fi
fi

# ---------- 8. done ----------
cat <<EOF

C2RS $tag is ready. Next steps:
  1. Copy your Carnivores 2 (or Ice Age) files into:
         $GAME_DIR          (must contain HUNTDAT/)
     and any mods into:
         $MODS_DIR
  2. Add to Steam (if it isn't there yet; either):
       - Steam: Add a Non-Steam Game -> browse to $WRAPPER
       - or right-click "C2RS Hunter Engine" in the Desktop Mode
         launcher -> "Add to Steam"
  3. Launch. In the GUI:
       Settings      -> add $MODS_DIR as a mod and add-on folder
       New instance  -> Base game: choose $GAME_DIR; Add-ons: add folders
                        from $MODS_DIR; Save and exit
       Instance box  -> Play

  Notes:
   - Saves: ~/.local/share/c2rs/ — per instance, survives SteamOS updates
   - Update to the newest release later:
       curl -fsSLO $SCRIPT_URL   (verify its SHA-256 as in steamdeck/README.md)
       bash installscript.sh --update
     It downloads only when a newer release exists, and keeps your instances.
   - If a SteamOS update ever leaves the game unable to find ALSA or libudev,
     re-run the script: it checks the libraries and repairs pacman's state.

EOF
