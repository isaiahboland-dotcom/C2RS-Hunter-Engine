//! The help line under the terminal's options: what the focused row does.

/// The help for the options row labelled `name` (`options.rs`'s labels).
pub(super) fn option_help(name: &str) -> &'static str {
    match name {
        "Controls" => {
            c2_core::text::tr(c2_core::text::Key::SettingsKeyboardBindKeysControllerChoose)
        }
        "Aggressiveness" => {
            c2_core::text::tr(c2_core::text::Key::SettingsHowReadilyTheAnimalsAttack)
        }
        "Density" => c2_core::text::tr(c2_core::text::Key::SettingsHowManyAnimalsAHuntPutsOnThe),
        "Sensitivity" => c2_core::text::tr(c2_core::text::Key::SettingsHowFastTheViewTurnsInAHunt),
        "Measurement" => {
            c2_core::text::tr(c2_core::text::Key::SettingsMetricOrUsUnitsForLengthsAndW)
        }
        "Language" => c2_core::text::tr(c2_core::text::Key::SettingsLanguageRestart),
        "Blood" => c2_core::text::tr(c2_core::text::Key::SettingsBloodSpraysAndTrails),
        "Death animation" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheCameraAroundADeadHunterOff)
        }
        "Allow all dinos to be trophies" => {
            c2_core::text::tr(c2_core::text::Key::SettingsAKillOfALandAmbientWithATrop)
        }
        "All dinos huntable" => {
            c2_core::text::tr(c2_core::text::Key::SettingsListsRoamingAddOnAnimalsInThe)
        }
        "Total number of secret dinos on map" => {
            c2_core::text::tr(c2_core::text::Key::SettingsUnpickedHuntableAnimalsOnTheMap)
        }
        "Dynamic time" => {
            c2_core::text::tr(c2_core::text::Key::SettingsADayAndNightCycleInTheHuntWi)
        }
        "Pitch black night" => {
            c2_core::text::tr(c2_core::text::Key::SettingsWithoutNightVisionTheNightIsNe)
        }
        "Map puts the gun away" => {
            c2_core::text::tr(c2_core::text::Key::SettingsOpeningTheMapHolstersTheWeapon)
        }
        "Multi ammo" => {
            c2_core::text::tr(c2_core::text::Key::SettingsWithTheTranquilizerAsksForHalf)
        }
        "Advanced observer mode" => {
            c2_core::text::tr(c2_core::text::Key::SettingsObservingTeleportFlyAndStopTime)
        }
        "Water animals on radar" => {
            c2_core::text::tr(c2_core::text::Key::SettingsFishAndMosasaurusKindsShowOnTh)
        }
        "Show secret dinosaurs on radar" => {
            c2_core::text::tr(c2_core::text::Key::SettingsOffDefaultTheOriginalSRadarOn)
        }
        "Hardcore survival" => {
            c2_core::text::tr(c2_core::text::Key::SettingsOnTheNightTimeSurvivalThisGame)
        }
        "Fire reloads when empty" => {
            c2_core::text::tr(c2_core::text::Key::SettingsFireReloadsAnEmptyWeaponThatNe)
        }
        "Rifle sway" => c2_core::text::tr(c2_core::text::Key::SettingsTheAimDriftsAsInThePcGameCtr),
        "Ammo as count (6/6)" => {
            c2_core::text::tr(c2_core::text::Key::SettingsOffBulletPicturesOnACountBoth)
        }
        "Hide HUD (menu only)" => {
            c2_core::text::tr(c2_core::text::Key::SettingsHidesTheRadarAmmunitionHintsAnd)
        }
        "Kill confirmation" => {
            c2_core::text::tr(c2_core::text::Key::SettingsWhatAKillShowsInAHuntNothing)
        }
        "Disable tranq notice" => {
            c2_core::text::tr(c2_core::text::Key::SettingsLeavesTheRedTranquilizedStampOf)
        }
        "Crosshair dot" => {
            c2_core::text::tr(c2_core::text::Key::SettingsASmallDotAtTheMiddleOfTheVie)
        }
        "Touch: lefty layout" => {
            c2_core::text::tr(c2_core::text::Key::SettingsMirrorsTheTouchControlsForTheL)
        }
        "Touch: fire button" => {
            c2_core::text::tr(c2_core::text::Key::SettingsLeftTheButtonReplacesBinoculars)
        }
        "Touch: tap to jump" => {
            c2_core::text::tr(c2_core::text::Key::SettingsAQuickTapOnTheLookAreaJumps)
        }
        "Touch: look speed" => {
            c2_core::text::tr(c2_core::text::Key::SettingsHowFastAFingerDragTurnsTheVie)
        }
        "Touch: invert look" => {
            c2_core::text::tr(c2_core::text::Key::SettingsInvertsTheTouchLookOnTopOfRev)
        }
        "Touch: button colour" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheDrawnTouchButtonsColourDhcO)
        }
        "Pause weapon / call pickers" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheHuntWaitsWhileAPickerIsOpe)
        }
        "DHC OS terminal" => {
            c2_core::text::tr(c2_core::text::Key::DhcOsThisTerminalOffTheOriginalMenus)
        }
        "DHC OS CRT effects" => {
            c2_core::text::tr(c2_core::text::Key::DhcOsScanlinesVignetteAndNoiseOverTh)
        }
        "DHC OS sounds" => c2_core::text::tr(c2_core::text::Key::DhcOsTheTerminalSBeeps),
        "DHC OS colour theme" => {
            c2_core::text::tr(c2_core::text::Key::DhcOsTheTerminalSColourGreenOrangeR)
        }
        "DHC OS menu theme" => c2_core::text::tr(c2_core::text::Key::DhcOsMenuThemeHelp),
        "DHC OS 3D specimens" => {
            c2_core::text::tr(c2_core::text::Key::DhcOsFieldGuideFilesShowATurning3d)
        }
        "DHC OS large menu text" => {
            c2_core::text::tr(c2_core::text::Key::DhcOsLargerTextAndButtonsForSmallSc)
        }
        crate::instance_rules::ADVANCED_DHC_UI => {
            c2_core::text::tr(c2_core::text::Key::DhcOsTheHuntSetupAsACarouselPrepara)
        }
        "Remember last hunt" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheHuntSetupStartsFromTheLast)
        }
        "View range" => {
            c2_core::text::tr(c2_core::text::Key::SettingsHowFarTheHuntSViewReachesBefo)
        }
        "Render distance" => {
            c2_core::text::tr(c2_core::text::Key::SettingsExtendsDrawingPastTheOriginalVi)
        }
        "Brightness" => c2_core::text::tr(c2_core::text::Key::SettingsTheHuntSBrightness),
        "Foliage distance" => {
            c2_core::text::tr(c2_core::text::Key::SettingsHowFarTreesAndRocksAreDrawnAs)
        }
        "Mobile radar" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheMapInTheMobileGameSStyle)
        }
        "Map: where you look" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheMapShowsWhichWayYouFace)
        }
        "Map zoom / pan" => {
            c2_core::text::tr(c2_core::text::Key::SettingsZoomTheMapWithTheWheelDragTo)
        }
        "Teleport (map)" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTravelToAMarkerOnTheMapWithA)
        }
        "High-end view" | "High-end view (experimental)" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheWholeMapInViewForFasterMac)
        }
        "Pretty underwater view" => {
            c2_core::text::tr(c2_core::text::Key::SettingsFogAndTintInTheWaterSColourU)
        }
        "Original underwater fog" => {
            c2_core::text::tr(c2_core::text::Key::SettingsUnderwaterFogThickensWithDepthA)
        }
        "Classic texture filter" => {
            c2_core::text::tr(c2_core::text::Key::SettingsSharpUnfilteredTexturesAsSoftwar)
        }
        "3D shadows" => {
            c2_core::text::tr(c2_core::text::Key::SettingsAnimalsCastShadowsOnTheGround)
        }
        "Bounded fleeing" => {
            c2_core::text::tr(c2_core::text::Key::SettingsScaredAnimalsStayInsideTheMapA)
        }
        "Resolution" => {
            c2_core::text::tr(c2_core::text::Key::SettingsLowerDrawsFewerPixelsAndRunsFa)
        }
        "Modern graphics" => {
            c2_core::text::tr(c2_core::text::Key::SettingsOptionalLooksEachOffByDefault)
        }
        "Animated waves" => c2_core::text::tr(c2_core::text::Key::SettingsASwellOnOpenWater),
        "Water depth tint" => {
            c2_core::text::tr(c2_core::text::Key::SettingsUnderWaterColoursDarkenWithDept)
        }
        "Sun and moon glow" => {
            c2_core::text::tr(c2_core::text::Key::SettingsHalosAroundTheSunAndMoon)
        }
        "Pretty water" => {
            c2_core::text::tr(c2_core::text::Key::SettingsTheWaterMirrorsTheWorldCostsFr)
        }
        "Sun through fog" => c2_core::text::tr(c2_core::text::Key::SettingsFogGlowsTowardsTheSun),
        "Desaturated night" => {
            c2_core::text::tr(c2_core::text::Key::SettingsAGreyerDarkerNightWithoutNight)
        }
        "Underwater effects" => c2_core::text::tr(c2_core::text::Key::SettingsABlueUnderwaterView),
        "Mouse sensitivity" => {
            c2_core::text::tr(c2_core::text::Key::SettingsHowFastTheMouseTurnsTheView)
        }
        "Reverse mouse" => c2_core::text::tr(c2_core::text::Key::SettingsInvertsTheMouseSUpAndDown),
        "Button hints" => {
            c2_core::text::tr(c2_core::text::Key::SettingsShowsTheButtonsInTheHuntAndTh)
        }
        _ => "",
    }
}

/// The help for the trophies row.
pub(super) fn clear_help(unlocked: usize) -> String {
    match unlocked {
        0 => c2_core::text::tr(c2_core::text::Key::SettingsNoUnlockedTrophiesInTheRoom).into(),
        1 => c2_core::text::tr(c2_core::text::Key::SettingsRemovesThe1UnlockedTrophyAfter).into(),
        n => c2_core::text::trf(
            c2_core::text::Key::SettingsRemovesTheUnlockedTrophiesAfter,
            &[&n],
        ),
    }
}

/// The help for a benchmark row.
pub(super) fn benchmark_help(pass: crate::benchmark::Pass) -> &'static str {
    match pass {
        crate::benchmark::Pass::Fast => {
            c2_core::text::tr(c2_core::text::Key::SettingsOneMapAtDayDawnAndNightAbout)
        }
        crate::benchmark::Pass::Full => {
            c2_core::text::tr(c2_core::text::Key::SettingsThreeMapsAtDayDawnAndNightAbo)
        }
    }
}

/// The help for a key binding row.
pub(super) fn key_help(action: &str, pad: bool) -> String {
    if pad {
        c2_core::text::trf(
            c2_core::text::Key::SettingsSelectThenPressTheControllerBut,
            &[&action],
        )
    } else {
        c2_core::text::trf(
            c2_core::text::Key::SettingsSelectThenPressTheNewKeyOrMou,
            &[&action],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::options::{
        Opt, CONTROLS_MODE, GAME_OPTS, LARGE_MENU, MOUSE_OPTS, VIDEO_OPTS,
    };
    use super::*;

    #[test]
    fn every_option_has_a_help_line() {
        let all = GAME_OPTS.iter().chain(&VIDEO_OPTS).chain(&MOUSE_OPTS);
        for o in all.chain([&LARGE_MENU, &CONTROLS_MODE]) {
            let name = match o {
                Opt::Slider(n, _)
                | Opt::Toggle(n, _, _)
                | Opt::PcSlider(n, _)
                | Opt::PcToggle(n, _)
                | Opt::MenuTheme(n) => n,
                Opt::Header(_) | Opt::ClearTrophies | Opt::GetFromPc | Opt::Benchmark(_) => {
                    continue
                }
            };
            assert!(!option_help(name).is_empty(), "{name}");
        }
    }
}
