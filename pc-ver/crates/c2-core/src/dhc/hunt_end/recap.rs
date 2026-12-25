//! A finished hunt's recap, in words.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::vitals_offline;
use crate::game::{Ending, HuntKind, HuntSummary, SummaryKill, TrophyFate, Unbanked};

/// A kill's line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecapRow {
    /// The animal, with its skin's name.
    pub animal: String,
    /// `TRANQ`, `NOT TARGET`.
    pub tags: Vec<&'static str>,
    pub weapon: String,
    pub range: String,
    /// Empty without a trophy column ([`RecapText::trophies`]).
    pub trophy: String,
    /// Empty without a points column ([`RecapText::points`]).
    pub points: String,
}

/// A recap, top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecapText {
    pub title: &'static str,
    /// How the hunter died.
    pub death: Option<String>,
    /// Time, shots and kills; the time of day is the platform's to add.
    pub area: String,
    pub stats: String,
    /// Over the list.
    pub heading: Option<&'static str>,
    /// Whether the list has a trophy column, and a points column.
    pub trophies: bool,
    pub points: bool,
    pub rows: Vec<RecapRow>,
    /// Instead of the list.
    pub empty: Option<&'static str>,
    /// Under the list.
    pub totals: Vec<String>,
    /// The blinking line at the bottom (a death).
    pub vitals: Option<&'static str>,
}

fn kills(n: usize) -> String {
    crate::text::trf(
        crate::text::Key::DhcOsKill,
        &[&n, &(if n == 1 { "" } else { "s" })],
    )
}

fn trophy(fate: TrophyFate) -> String {
    match fate {
        TrophyFate::Unkept => "none".to_string(),
        TrophyFate::Stand(t) => crate::text::trf(crate::text::Key::DhcOsStand, &[&(t + 1)]),
        TrophyFate::Replaced(t) => {
            crate::text::trf(crate::text::Key::DhcOsStandReplaced, &[&(t + 1)])
        }
        TrophyFate::NoStand => crate::text::tr(crate::text::Key::DhcOsNoFreeStand).to_string(),
        TrophyFate::Overflow | TrophyFate::Archived => {
            crate::text::tr(crate::text::Key::DhcOsOverflowArchive).to_string()
        }
        TrophyFate::Waiting => crate::text::tr(crate::text::Key::DhcOsOverflowWaiting).to_string(),
        TrophyFate::Overwritten => {
            crate::text::tr(crate::text::Key::DhcOsReplacedLater).to_string()
        }
    }
}

impl HuntSummary {
    /// The recap's title.
    pub fn title(&self) -> &'static str {
        match (self.ending, self.kind) {
            (Ending::Died, _) => crate::text::tr(crate::text::Key::DhcOsYouDied),
            (Ending::Forfeited, _) => crate::text::tr(crate::text::Key::DhcOsHuntForfeited),
            (_, HuntKind::Survival) => crate::text::tr(crate::text::Key::DhcOsSurvivalEnded),
            _ => crate::text::tr(crate::text::Key::DhcOsHuntSuccessful),
        }
    }

    /// "You were eaten by Velociraptor."
    fn death_line(&self) -> Option<String> {
        let d = self.death.as_ref()?;
        let how = ["eaten", "drowned", "fell", "killed"];
        let how = usize::try_from(d.kind)
            .ok()
            .and_then(|k| how.get(k))
            .unwrap_or(&"killed");
        Some(if d.killer.is_empty() {
            crate::text::trf(crate::text::Key::DhcOsYouWere, &[&how])
        } else {
            crate::text::trf(crate::text::Key::DhcOsYouWereBy, &[&how, &d.killer])
        })
    }

    fn row(&self, k: &SummaryKill, trophies: bool, points: bool) -> RecapRow {
        let mut tags = Vec::new();
        if k.tranq {
            tags.push(crate::text::tr(crate::text::Key::DhcOsTranq));
        }
        if k.off_target {
            tags.push(crate::text::tr(crate::text::Key::DhcOsNotTarget));
        }
        RecapRow {
            animal: if k.skin.is_empty() {
                k.animal.clone()
            } else {
                format!("{} ({})", k.animal, k.skin)
            },
            tags,
            weapon: k.weapon.clone(),
            range: if self.imperial {
                crate::text::trf(
                    crate::text::Key::DhcOsFt,
                    &[&format_args!("{:.0}", k.range / 0.3)],
                )
            } else {
                format!("{:.0} m", k.range)
            },
            trophy: if trophies {
                trophy(k.trophy)
            } else {
                String::new()
            },
            points: if points {
                format!("+{}", k.points)
            } else {
                String::new()
            },
        }
    }

    /// The recap in words, where a survival left alive writes its save.
    pub fn recap(&self) -> RecapText {
        self.recap_keeping(true)
    }

    /// The recap in words. `survival_saved`: a survival left alive writes
    /// its save here; where it writes only the record (the Wii U), the recap
    /// does not say it was saved.
    pub fn recap_keeping(&self, survival_saved: bool) -> RecapText {
        let survival = self.kind == HuntKind::Survival;
        let died = self.ending == Ending::Died;
        let banked = self.banked();
        let trophies = banked && !survival;
        // A mission left alive with its trophies off shows no points.
        let points = !survival && self.mission_unbanked.is_none();
        let n = self.kills.len();
        let time = crate::text::trf(
            crate::text::Key::DhcOsInTheField,
            &[
                &format_args!("{:02}", self.seconds / 60),
                &format_args!("{:02}", self.seconds % 60),
            ],
        );
        let stats = if survival {
            crate::text::trf(crate::text::Key::DhcOsWave, &[&time, &self.wave, &kills(n)])
        } else {
            crate::text::trf(crate::text::Key::DhcOsShotsKills, &[&time, &self.shots, &n])
        };
        let mut totals = Vec::new();
        if survival {
            totals.push(crate::text::trf(
                crate::text::Key::DhcOsWave2,
                &[&self.wave, &kills(n)],
            ));
            totals.push(crate::text::trf(
                crate::text::Key::DhcOsFinalScore,
                &[&self.score],
            ));
            totals.push(if self.score > self.best_score {
                crate::text::tr(crate::text::Key::DhcOsNewHighScore).to_string()
            } else {
                crate::text::trf(crate::text::Key::DhcOsHighestScore, &[&self.best_score])
            });
            if banked {
                let saved = if survival_saved {
                    crate::text::tr(crate::text::Key::DhcOsSaved)
                } else {
                    crate::text::tr(crate::text::Key::DhcOsRecordOnlyNoSave)
                };
                totals.push(saved.to_string());
            }
        } else if banked {
            totals.push(crate::text::trf(
                crate::text::Key::DhcOsTotalPts,
                &[&kills(n), &self.points()],
            ));
            totals.push(crate::text::trf(
                crate::text::Key::DhcOsAccountSaved,
                &[&self.account, &self.account_after()],
            ));
        } else if let Some(why) = self.mission_unbanked {
            totals.push(
                match why {
                    Unbanked::TrophiesOff => {
                        crate::text::tr(crate::text::Key::DhcOsNoPointsBankedTrophiesOff)
                    }
                    Unbanked::Left => crate::text::tr(crate::text::Key::DhcOsNoPointsBankedLeftThe),
                }
                .to_string(),
            );
        } else if self.points() > 0 {
            totals.push(crate::text::trf(
                crate::text::Key::DhcOsPtsAndItsTrophiesLost,
                &[&self.points()],
            ));
        } else {
            totals.push(crate::text::tr(crate::text::Key::DhcOsNothingBanked).to_string());
        }
        // The record keeps the kills of a hunt that banked nothing.
        if !banked && n > 0 {
            totals.push(crate::text::tr(crate::text::Key::DhcOsKillsStayInTheField).to_string());
        }
        RecapText {
            title: self.title(),
            death: self.death_line().filter(|_| died),
            area: self.area.clone(),
            stats,
            heading: (!banked && !survival && self.mission_unbanked.is_none() && n > 0).then_some(
                crate::text::tr(crate::text::Key::DhcOsKillsThisHuntNotBanked),
            ),
            trophies,
            points,
            rows: self
                .kills
                .iter()
                .map(|k| self.row(k, trophies, points))
                .collect(),
            empty: (n == 0).then_some(crate::text::tr(
                crate::text::Key::DhcOsNoKillsRecordedThisHunt,
            )),
            totals,
            vitals: died.then_some(vitals_offline()),
        }
    }
}
