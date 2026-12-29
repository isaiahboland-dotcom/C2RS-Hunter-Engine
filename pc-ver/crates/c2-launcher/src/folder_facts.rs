//! Questions about game folders that drawing asks every frame. Each answer
//! takes directory scans, slow on a phone's shared storage, so it is kept for
//! a moment. The folders change outside the launcher too, so no answer is kept
//! longer than [`KEEP`], and the launcher's own changes [`forget`] them all.
//!
//! For drawing only: code that acts on a folder asks it directly.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long an answer is used before the folder is looked at again.
const KEEP: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Question {
    Describe,
    PhoneGame,
    PhoneKit,
    ApkGame,
    IsDir,
}

#[derive(Clone, Copy)]
enum Answer {
    Yes(bool),
    Kind(Option<&'static str>),
    /// Whether a game is from an APK; `None`: no game.
    Apk(Option<bool>),
}

type Kept = HashMap<(Question, PathBuf), (Instant, Answer)>;

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::default();
}

fn ask(question: Question, dir: &Path, read: impl FnOnce() -> Answer) -> Answer {
    let key = (question, dir.to_path_buf());
    let fresh = KEPT.with_borrow(|k| {
        k.get(&key)
            .filter(|(at, _)| at.elapsed() < KEEP)
            .map(|(_, a)| *a)
    });
    fresh.unwrap_or_else(|| {
        let answer = read();
        KEPT.with_borrow_mut(|k| k.insert(key, (Instant::now(), answer)));
        answer
    })
}

fn yes(question: Question, dir: &Path, read: impl FnOnce() -> bool) -> bool {
    matches!(
        ask(question, dir, || Answer::Yes(read())),
        Answer::Yes(true)
    )
}

/// Forgets every answer: the launcher changed a folder, or was told of one.
pub(crate) fn forget() {
    KEPT.with_borrow_mut(Kept::clear);
}

/// [`crate::config::describe_game`].
pub(crate) fn describe(dir: &Path) -> Option<&'static str> {
    match ask(Question::Describe, dir, || {
        Answer::Kind(crate::config::describe_game(dir))
    }) {
        Answer::Kind(kind) => kind,
        _ => None,
    }
}

/// [`crate::config::is_phone_game`].
pub(crate) fn phone_game(dir: &Path) -> bool {
    yes(Question::PhoneGame, dir, || {
        crate::config::is_phone_game(dir)
    })
}

/// [`crate::android::has_phone_kit`].
pub(crate) fn phone_kit(dir: &Path) -> bool {
    yes(Question::PhoneKit, dir, || {
        crate::android::has_phone_kit(dir)
    })
}

/// Whether the folder, which holds a game, is one built from an APK; `None`
/// if it holds no game.
pub(crate) fn apk_game(dir: &Path) -> Option<bool> {
    match ask(Question::ApkGame, dir, || {
        Answer::Apk(crate::recipe_page::holds_game(dir).then(|| {
            crate::config::find_ci(dir, c2_mods::mobile_base::SOURCE_APK).is_some()
                || crate::config::is_phone_game(dir)
        }))
    }) {
        Answer::Apk(apk) => apk,
        _ => None,
    }
}

/// [`Path::is_dir`].
pub(crate) fn is_dir(dir: &Path) -> bool {
    yes(Question::IsDir, dir, || dir.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_kept_until_forgotten() {
        let t = crate::safe_file::tests::Temp::new("folder-facts");
        let dir = t.file().with_extension("game");
        assert!(!is_dir(&dir));
        std::fs::create_dir_all(&dir).expect("dir");
        assert!(!is_dir(&dir), "kept, not read again");
        forget();
        assert!(is_dir(&dir));
    }
}
