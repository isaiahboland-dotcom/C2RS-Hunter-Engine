//! The words and buttons of the field menu, its questions and a failed
//! save, and the evacuation countdown.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::{Choice, HuntScreens, Page, Question};
use crate::game::Hunt;

/// A button: its label and, in the field menu, what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub choice: Choice,
    pub label: &'static str,
    /// Empty: none.
    pub note: String,
}

fn button(choice: Choice, label: &'static str, note: impl Into<String>) -> Button {
    Button {
        choice,
        label,
        note: note.into(),
    }
}

/// A dialog's words above its buttons.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Text {
    /// The terminal's heading.
    pub header: &'static str,
    /// At the heading's right; empty: none.
    pub status: &'static str,
    /// A question or notice; empty: none (the field menu).
    pub title: &'static str,
    pub lines: Vec<String>,
}

/// The countdown to leaving, shown while the hunt goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Countdown {
    pub title: &'static str,
    pub seconds: i32,
    pub note: &'static str,
}

/// The pending evacuation, if the hunter waits for one.
pub fn countdown(hunt: &Hunt) -> Option<Countdown> {
    let seconds = hunt.evacuation_seconds()?;
    Some(if hunt.exit_forfeits() {
        Countdown {
            title: crate::text::tr(crate::text::Key::DhcOsForfeitingTheHunt),
            seconds,
            note: crate::text::tr(crate::text::Key::DhcOsStayAliveThisCannotBe),
        }
    } else {
        Countdown {
            title: crate::text::tr(crate::text::Key::DhcOsPreparingForEvacuation),
            seconds,
            note: crate::text::tr(crate::text::Key::DhcOsStayAliveEvacuationCannotBe),
        }
    })
}

/// This hunt's kills and points so far.
fn tally(hunt: &Hunt) -> (usize, i32) {
    let points = hunt
        .kills
        .iter()
        .map(|k| k.score)
        .fold(0, i32::saturating_add);
    (hunt.kills.len(), points)
}

fn kills(n: usize) -> String {
    crate::text::trf(
        crate::text::Key::DhcOsKill,
        &[&n, &(if n == 1 { "" } else { "s" })],
    )
}

/// The field menu's rows.
fn menu_buttons(hunt: &Hunt, touch: bool, settings: bool) -> Vec<Button> {
    let mut v = vec![button(
        Choice::Resume,
        crate::text::tr(crate::text::Key::DhcOsResumeHunt),
        "",
    )];
    if touch && !hunt.paused {
        v.push(button(
            Choice::Pause,
            crate::text::tr(crate::text::Key::DhcOsPause),
            crate::text::tr(crate::text::Key::DhcOsFreezesTheHunt),
        ));
    }
    // Already on the way out: nothing else to ask for.
    if hunt.evacuation_seconds().is_some() {
        return v;
    }
    let o = &hunt.opts;
    // The platform's settings screen, at the bottom (the platform says
    // whether it has one).
    let settings_button = || {
        button(
            Choice::Settings,
            crate::text::tr(crate::text::Key::DhcOsSettings),
            "",
        )
    };
    if o.trophy {
        v.push(button(
            Choice::Leave,
            crate::text::tr(crate::text::Key::DhcOsLeaveTrophyRoom),
            crate::text::tr(crate::text::Key::DhcOsSavesTheRoom),
        ));
        v.extend(settings.then(settings_button));
        return v;
    }
    v.push(if hunt.exit_forfeits() {
        button(
            Choice::Forfeit,
            crate::text::tr(crate::text::Key::DhcOsForfeitHunt),
            crate::text::tr(crate::text::Key::DhcOsTrophiesAndPointsAreLost),
        )
    } else if hunt.survival.is_some() {
        button(
            Choice::Leave,
            crate::text::tr(crate::text::Key::DhcOsEndSurvival),
            crate::text::tr(crate::text::Key::DhcOsEndsItAtOnce),
        )
    } else if o.observer {
        button(
            Choice::Leave,
            crate::text::tr(crate::text::Key::DhcOsLeave),
            crate::text::tr(crate::text::Key::DhcOsEvacuationTakes4S),
        )
    } else {
        button(
            Choice::Leave,
            crate::text::tr(crate::text::Key::DhcOsLeaveHunt),
            crate::text::tr(crate::text::Key::DhcOsEvacuationTakes4SThen),
        )
    });
    // Nothing to restart while the hardcore zones are picked.
    if hunt.deploying().is_none() {
        v.push(button(
            Choice::Restart,
            crate::text::tr(crate::text::Key::DhcOsRestartHunt),
            crate::text::tr(crate::text::Key::DhcOsDiscardsThisHunt),
        ));
    }
    v.extend(settings.then(settings_button));
    v
}

impl HuntScreens {
    /// The open dialog's buttons (none: no dialog).
    pub fn buttons(&self, hunt: &Hunt) -> Vec<Button> {
        let Some(d) = self.dialog() else {
            return Vec::new();
        };
        match d.page() {
            Page::Menu => menu_buttons(hunt, self.touch, self.settings),
            Page::Confirm(q) => vec![
                button(
                    Choice::KeepHunting,
                    crate::text::tr(crate::text::Key::DhcOsKeepHunting),
                    "",
                ),
                match q {
                    Question::Restart => button(
                        Choice::ConfirmRestart,
                        crate::text::tr(crate::text::Key::DhcOsRestart),
                        "",
                    ),
                    Question::Forfeit => button(
                        Choice::ConfirmForfeit,
                        crate::text::tr(crate::text::Key::DhcOsForfeit),
                        "",
                    ),
                },
            ],
            Page::Recap { summary, exit_game } => {
                let again = if summary.ending == crate::game::Ending::Died {
                    button(
                        Choice::Retry,
                        crate::text::tr(crate::text::Key::DhcOsRetry),
                        "",
                    )
                } else {
                    button(
                        Choice::TryAgain,
                        crate::text::tr(crate::text::Key::DhcOsTryAgain),
                        "",
                    )
                };
                let exit = if *exit_game {
                    crate::text::tr(crate::text::Key::DhcOsExitGame)
                } else {
                    crate::text::tr(crate::text::Key::DhcOsExitToMenu)
                };
                vec![again, button(Choice::Exit, exit, "")]
            }
            Page::SaveFailed { restarts, .. } => vec![
                button(
                    Choice::SaveAgain,
                    crate::text::tr(crate::text::Key::DhcOsSaveAgain),
                    "",
                ),
                button(
                    Choice::DropSave,
                    if *restarts {
                        crate::text::tr(crate::text::Key::DhcOsRestartWithoutSaving)
                    } else {
                        crate::text::tr(crate::text::Key::DhcOsLeaveWithoutSaving)
                    },
                    "",
                ),
            ],
            Page::ConfirmDrop { .. } => vec![
                button(
                    Choice::KeepTrying,
                    crate::text::tr(crate::text::Key::DhcOsKeepTrying),
                    "",
                ),
                button(
                    Choice::ConfirmDrop,
                    crate::text::tr(crate::text::Key::DhcOsDiscardHunt),
                    "",
                ),
            ],
        }
    }

    /// The open dialog's words; a recap's are [`HuntSummary::recap`]'s.
    ///
    /// [`HuntSummary::recap`]: crate::game::HuntSummary::recap
    pub fn text(&self, hunt: &Hunt) -> Text {
        let Some(d) = self.dialog() else {
            return Text::default();
        };
        let link = crate::text::tr(crate::text::Key::DhcOsDhcOsFieldLink);
        let (n, points) = tally(hunt);
        match d.page() {
            Page::Menu => {
                let status = if hunt.paused {
                    crate::text::tr(crate::text::Key::DhcOsPaused)
                } else {
                    crate::text::tr(crate::text::Key::DhcOsLinkLiveAnimalsAreStill)
                };
                let o = &hunt.opts;
                let mut lines = vec![if o.trophy {
                    crate::text::tr(crate::text::Key::DhcOsTrophyRoom).to_string()
                } else if o.observer {
                    crate::text::tr(crate::text::Key::DhcOsObserver).to_string()
                } else if hunt.survival.is_some() {
                    crate::text::trf(
                        crate::text::Key::DhcOsSurvivalWave,
                        &[&hunt.wave(), &kills(n)],
                    )
                } else {
                    let saved = if hunt.exit_forfeits() {
                        crate::text::tr(crate::text::Key::DhcOsSavedOnlyByTheShip)
                    } else {
                        crate::text::tr(crate::text::Key::DhcOsSavedOnLeaving)
                    };
                    crate::text::trf(
                        crate::text::Key::DhcOsThisHuntPts,
                        &[&kills(n), &points, &saved],
                    )
                }];
                if let Some(c) = countdown(hunt) {
                    lines.push(crate::text::trf(
                        crate::text::Key::DhcOsSecondsLeft,
                        &[&c.title, &c.seconds],
                    ));
                }
                Text {
                    header: link,
                    status,
                    title: "",
                    lines,
                }
            }
            Page::Confirm(q) => {
                let counts = !hunt.opts.observer && hunt.survival.is_none();
                let (title, first) = match q {
                    Question::Restart => (
                        crate::text::tr(crate::text::Key::DhcOsDiscardThisHunt),
                        if counts {
                            crate::text::trf(
                                crate::text::Key::DhcOsPointsAndTheirTrophiesAre,
                                &[&points],
                            )
                        } else {
                            crate::text::tr(crate::text::Key::DhcOsANewOneStarts).to_string()
                        },
                    ),
                    Question::Forfeit => (
                        crate::text::tr(crate::text::Key::DhcOsForfeitThisHunt),
                        crate::text::trf(
                            crate::text::Key::DhcOsLeavingWithoutTheShipLoses,
                            &[&points],
                        ),
                    ),
                };
                let mut lines = vec![first];
                if n > 0 {
                    lines.push(
                        crate::text::tr(crate::text::Key::DhcOsKillsStayInTheField).to_string(),
                    );
                }
                Text {
                    header: link,
                    status: if hunt.paused {
                        crate::text::tr(crate::text::Key::DhcOsPaused)
                    } else {
                        crate::text::tr(crate::text::Key::DhcOsLinkLive)
                    },
                    title,
                    lines,
                }
            }
            Page::Recap { .. } => Text {
                header: crate::text::tr(crate::text::Key::DhcOsDhcOsDebrief),
                ..Text::default()
            },
            Page::SaveFailed { reason, .. } => Text {
                header: crate::text::tr(crate::text::Key::DhcOsDhcOsDebrief),
                status: "",
                title: crate::text::tr(crate::text::Key::DhcOsHuntNotSaved),
                lines: vec![reason.clone()],
            },
            Page::ConfirmDrop { reason, .. } => Text {
                header: crate::text::tr(crate::text::Key::DhcOsDhcOsDebrief),
                status: "",
                title: crate::text::tr(crate::text::Key::DhcOsDiscardTheUnsavedHunt),
                lines: vec![
                    crate::text::tr(crate::text::Key::DhcOsWhatCouldNotBeSaved).to_string(),
                    reason.clone(),
                ],
            },
        }
    }
}
