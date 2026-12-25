//! Updating the app that is running: confirm, download, put it in place, or
//! say where the new one is if the console will not.

use alloc::{string::String, vec::Vec};

use c2_net::app::{parse_version, AppForm};

use super::super::pairing::Address;
use super::super::remote::{mb, Build, Credentials};
use super::super::target::Target;
use super::super::update::{self, RunningApp};
use super::super::view::View;
use super::super::{Kind, Platform};
use super::{ask, back, stopped, transfer};

fn update_button() -> &'static str {
    crate::text::tr(crate::text::Key::OtherUpdate)
}

/// The app's line in the list of what the PC has.
pub(super) fn label(app: &RunningApp, build: &Build) -> String {
    let (mine, theirs) = (parse_version(&app.version), parse_version(&build.version));
    let what = if theirs > mine {
        crate::text::tr(crate::text::Key::OtherUpdateThisAppTo)
    } else if theirs == mine {
        crate::text::tr(crate::text::Key::OtherInstallThisAppAgain)
    } else {
        crate::text::tr(crate::text::Key::OtherGoBackToTheOlder)
    };
    crate::text::trf(
        crate::text::Key::OtherText3,
        &[&what, &build.version, &mb(build.bytes)],
    )
}

/// `true`: the app was replaced and has to be closed.
pub(super) fn update<P: Platform>(
    p: &mut P,
    app: &RunningApp,
    who: Credentials,
    at: Address,
    build: &Build,
) -> bool {
    let mut lines = alloc::vec![
        crate::text::trf(crate::text::Key::OtherThisApp, &[&app.version]),
        crate::text::trf(
            crate::text::Key::OtherOnThePc,
            &[&build.version, &mb(build.bytes)]
        ),
    ];
    if parse_version(&build.version) < parse_version(&app.version) {
        lines.push(crate::text::tr(crate::text::Key::OtherThePcSAppIs).into());
    }
    lines.push(crate::text::tr(crate::text::Key::OtherGamesPacksAndSavesAre).into());
    if ask(
        p,
        crate::text::tr(crate::text::Key::OtherAppUpdate),
        &lines,
        &[update_button(), back()],
    )
    .as_deref()
        != Some(update_button())
    {
        return false;
    }
    if !app.found(p.card()) {
        let lines = [crate::text::trf(
            crate::text::Key::OtherThisAppSFileIs,
            &[&app.path()],
        )];
        ask(
            p,
            crate::text::tr(crate::text::Key::OtherNotUpdated),
            &lines,
            &[back()],
        );
        return false;
    }
    let target = Target::App(app.clone());
    loop {
        match transfer::install(p, &target, who, at, build, 1) {
            Ok(_) => break,
            Err(e) => {
                if !stopped(p, &e) {
                    return false;
                }
            }
        }
    }
    let view = View::new(crate::text::tr(crate::text::Key::OtherAppUpdate))
        .line(crate::text::tr(crate::text::Key::OtherInstallingTheNewApp))
        .line(crate::text::tr(crate::text::Key::OtherDoNotTurnTheConsole));
    p.working(&view);
    let done = match app.form {
        AppForm::Cia => {
            let staged = app.staged();
            p.install_title(&staged).inspect(|()| {
                // The system has its own copy now.
                let _ = p.card().remove(&staged);
            })
        }
        _ => update::swap(p.card(), app, &build.version),
    };
    match done {
        Ok(()) => {
            let lines = [
                crate::text::trf(crate::text::Key::OtherVersionIsInstalled, &[&build.version]),
                crate::text::tr(crate::text::Key::OtherStartTheAppAgainTo).into(),
            ];
            ask(
                p,
                crate::text::tr(crate::text::Key::OtherUpdated),
                &lines,
                &[crate::text::tr(crate::text::Key::OtherClose)],
            );
            true
        }
        Err(why) => {
            let lines = by_hand(p, app, why);
            ask(
                p,
                crate::text::tr(crate::text::Key::OtherNotReplaced),
                &lines,
                &[back()],
            );
            false
        }
    }
}

/// What to tell the player when the console would not take the new app.
fn by_hand<P: Platform>(p: &mut P, app: &RunningApp, why: String) -> Vec<String> {
    let mut lines = alloc::vec![crate::text::trf(
        crate::text::Key::OtherTheConsoleDidNotTake,
        &[&why]
    )];
    if app.form == AppForm::Cia {
        lines.push(crate::text::tr(crate::text::Key::OtherTheAppYouHaveIs).into());
        lines.push(crate::text::trf(
            crate::text::Key::OtherToFinishInstallWithFbi,
            &[&app.staged()],
        ));
        return lines;
    }
    if matches!(p.card().kind(&app.path()), Ok(Kind::File(_))) {
        lines.push(crate::text::tr(crate::text::Key::OtherTheAppYouHaveIs).into());
    } else {
        lines.push(crate::text::trf(
            crate::text::Key::OtherYourAppIsNow,
            &[&app.previous_path()],
        ));
    }
    lines.push(crate::text::trf(
        crate::text::Key::OtherTheNewOneIs,
        &[&app.staged()],
    ));
    lines.push(crate::text::trf(
        crate::text::Key::OtherToFinishPutTheSd,
        &[&app.path()],
    ));
    lines
}
