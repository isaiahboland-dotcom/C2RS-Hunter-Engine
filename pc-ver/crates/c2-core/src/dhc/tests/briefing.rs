use alloc::format;
use alloc::string::ToString;
use alloc::vec;

use c2_formats::world::World;

use super::*;
use crate::dhc::missions::State;
use crate::dhc::terminal::{Action, MainItem, Screen, Terminal};
use crate::dhc::{Item, Rules};

/// The missions of `lines` (`_WORLD.TXT` lines) on one map with two starts
/// and two exits.
fn missions(lines: &str) -> Missions {
    let head =
        "area area1\nspawn s1 10 20\nspawn s2 30 40\nextraction x1 500 600\nextraction x2 700 800\n";
    Missions::from_world(&World::parse(format!("{head}{lines}").as_bytes()))
}

fn cat() -> Catalog {
    let mut area = Item::new("Island", 0);
    area.stem = "AREA1".into();
    Catalog {
        areas: vec![area],
        animals: ["Rex", "Raptor", "Moa"].map(|n| Item::new(n, 1)).into(),
        weapons: ["Shotgun", "Rifle"].map(|n| Item::new(n, 1)).into(),
        equipment: ["Radar", "Double Ammo"].map(|n| Item::new(n, 1)).into(),
    }
}

/// The Shotgun holds 8 and fires darts, the Rifle 5 and does not.
fn facts(k: usize) -> GunFacts {
    [(8, true), (5, false)]
        .map(|(rounds, tranq)| GunFacts { rounds, tranq })
        .get(k)
        .copied()
        .unwrap_or_default()
}

fn brief(lines: &str, half: bool) -> Briefing {
    Briefing::new(&missions(lines), 0, &cat(), &[], half, &facts).expect("playable")
}

fn names(b: &Briefing) -> Vec<&str> {
    b.shows.iter().map(|s| s.name.as_str()).collect()
}

#[test]
fn the_showcase_leads_with_the_boss_then_targets_then_placed() {
    let b = brief(
        "mission m\nanimal Moa\nanimal Rex\nanimal Raptor\nweapon Rifle\nkill 2 Rex\ndino 5 6 Raptor\ndino 7 8 Rex\n",
        false,
    );
    assert_eq!(names(&b), ["Rex", "Raptor", "Moa"]);
    assert_eq!(b.shows[2].role, Role::default());
    assert!(b.shows[0].role.placed && b.shows[0].role.kills == 2);
    assert_eq!(b.shows[0].role.label(), "TARGET x2 / PLACED");
    let b = brief(
        "mission m\nkind horde extract\nwave_every 30\npool 1 Raptor\nboss Rex\nweapon Rifle\n",
        false,
    );
    assert_eq!(names(&b), ["Rex", "Raptor"]);
    assert!(b.shows[0].role.boss && b.shows[1].role.waves);
}

#[test]
fn a_mission_that_names_no_dinosaur_shows_its_animals() {
    let b = brief("mission m\nanimal Moa\nanimal Rex\nweapon Rifle\n", false);
    assert_eq!(names(&b), ["Moa", "Rex"]);
    assert_eq!(b.shows[0].role.label(), "WILDLIFE");
    // Kills of any animal make each of them a target.
    let b = brief(
        "mission m\nanimal Moa\nanimal Rex\nweapon Rifle\nkill 3\n",
        false,
    );
    assert!(b.shows.iter().all(|s| s.role.any));
}

fn extra(name: &str, own: &str) -> Extra {
    Extra {
        name: name.into(),
        own: own.into(),
    }
}

fn shown(lines: &str, extra: &[Extra]) -> Vec<(String, String)> {
    shows(&missions(lines), 0, &cat(), extra)
        .into_iter()
        .map(|s| (s.name, s.role.label()))
        .collect()
}

#[test]
fn the_hunts_other_animals_are_shown_as_unlicensed() {
    let m = "mission m\nanimal Rex\nweapon Rifle\nkill 1 Rex\n";
    let more = [
        extra("Rex", "Rex (M)"),
        extra("Kraken", "Kraken"),
        extra("Moa", "Moa"),
    ];
    let pair = |n: &str, l: &str| (n.to_string(), l.to_string());
    assert_eq!(
        shown(m, &more),
        [
            pair("Rex", "TARGET x1"),
            pair("Moa", "UNLICENSED"),
            pair("Kraken", "UNLICENSED"),
        ]
    );
}

#[test]
fn a_roster_keeps_its_animals_out_of_the_showcase_too() {
    let m = "mission m\nkind extract\nanimal Rex\nanimal Moa\nanimal Raptor\nweapon Rifle\n\
             dino 5 6 Raptor\nroster blacklist Moa\nroster blacklist Raptor\n";
    let names: Vec<String> = shown(m, &[]).into_iter().map(|s| s.0).collect();
    assert_eq!(names, ["Raptor", "Rex"], "a placed one stays");
}

#[test]
fn hidden_dinosaurs_are_left_out_but_never_the_ones_to_kill() {
    let base = "mission m\nanimal Rex\nanimal Moa\nanimal Raptor\nweapon Rifle\n";
    let more = [extra("Titan", "Titan (blue)"), extra("Kraken", "Kraken")];
    let names = |lines: &str| -> Vec<String> {
        let all = shown(&format!("{base}{lines}"), &more);
        all.into_iter().map(|s| s.0).collect()
    };
    let some = "kill 1 Rex\nbrief_hide rex\nbrief_hide Moa\nbrief_hide Titan (blue)\n";
    assert_eq!(names(some), ["Rex", "Raptor", "Kraken"]);
    assert_eq!(names("kill 1 Rex\nbrief_hide_all on\n"), ["Rex"]);
    // Each animal that counts for "any of them" is one to know.
    assert_eq!(
        names("kill 2\nbrief_hide_all on\n"),
        ["Rex", "Moa", "Raptor"]
    );
    // Nothing to kill: nothing is left, and the briefing still opens.
    assert!(names("brief_hide_all on\n").is_empty());
    assert!(brief(&format!("{base}brief_hide_all on\n"), false)
        .shows
        .is_empty());
}

#[test]
fn a_dinosaur_the_menu_lacks_comes_last_without_a_picture() {
    let b = brief(
        "mission m\nanimal Rex\nweapon Rifle\nkill 1 Kraken\nkill 1 Rex\n",
        false,
    );
    assert_eq!(names(&b), ["Rex", "Kraken"]);
    assert_eq!(b.shows[1].item, None);
}

const GUNS: &str = "mission m\nanimal Rex\nweapon Shotgun\nweapon Rifle\n";

fn tranq(lines: &str, half: bool) -> Vec<Tranq> {
    brief(&format!("{GUNS}{lines}"), half)
        .guns
        .iter()
        .map(|g| g.tranq)
        .collect()
}

/// The hunt's rule (`Hunt::start_mission`): the mission's setting, else the
/// gun's own.
#[test]
fn a_gun_fires_darts_when_the_mission_or_else_the_gun_says_so() {
    use Tranq::*;
    assert_eq!(tranq("", false), [On, Off]);
    assert_eq!(tranq("tranq on Rifle\n", false), [On, On]);
    assert_eq!(tranq("tranq off Shotgun\n", false), [Off, Off]);
    assert_eq!(tranq("tranq on Rifle\n", true), [Half, Half]);
    assert_eq!(tranq("tranq off Shotgun\n", true), [Off, Off]);
}

#[test]
fn rounds_are_the_missions_or_the_guns_own_load() {
    let rounds = |lines: &str, d| -> Vec<Option<u32>> {
        let b = brief(&format!("{GUNS}{lines}"), d);
        b.guns.iter().map(|g| g.rounds).collect()
    };
    assert_eq!(rounds("ammo 3 Rifle\n", false), [Some(8), Some(3)]);
    // Double ammo doubles the full load, not the mission's count.
    assert_eq!(
        rounds("equipment Double Ammo\nammo 3 Rifle\n", false),
        [Some(16), Some(3)]
    );
    // Split or not, the rounds are the whole load.
    assert_eq!(rounds("tranq off Shotgun\n", true), [Some(8), Some(5)]);
    assert_eq!(rounds("ammo 6 Shotgun\n", true), [Some(6), Some(5)]);
    let unknown = Briefing::new(&missions(GUNS), 0, &cat(), &[], false, &|_| {
        GunFacts::default()
    });
    assert_eq!(unknown.unwrap().guns[0].ammo(), "Full load");
}

#[test]
fn the_points_are_the_hunts_own() {
    let b = brief(GUNS, false);
    assert_eq!(b.starts, [[10.0, 20.0], [30.0, 40.0]]);
    assert_eq!(b.exits.len(), 2);
    let b = brief(
        &format!("{GUNS}spawn_pin 90 91\nextract_zone 300 400 9 15\n"),
        false,
    );
    assert_eq!(b.starts, [[90.0, 91.0]]);
    assert_eq!((b.exits[0].cell, b.exits[0].radius), ([300.0, 400.0], 9.0));
    assert!(b.rules.contains(&"Stay at the exit for 15 s".to_string()));
}

#[test]
fn the_rules_start_with_the_goal_and_the_limit() {
    let b = brief(
        "mission m\nanimal Rex\nweapon Rifle\nequipment Radar\nkill 2 Rex\nlimit 90\ntime night\ntrophies on\n",
        false,
    );
    assert_eq!(
        b.rules,
        [
            "Hunt 2: Rex",
            "Then leave by an exit",
            "Time limit 1:30",
            "Time of day: Night",
            "Gear: Radar",
            "Leaving early fails it",
            "Trophies and points are kept",
        ]
    );
    let b = brief(
        "mission m\nkind defend\nwave_every 45\nresupply 120\npool 1 Rex\nguard circle 100 100 20\nweapon Rifle\nlimit 300\n",
        false,
    );
    assert!(b.exits.is_empty());
    assert_eq!(b.rules[0], "Defend the area until time is up");
    assert!(b.rules.contains(&"A wave every 0:45".to_string()));
    assert!(b.rules.contains(&"Resupply every 2:00".to_string()));
}

#[test]
fn the_terminal_browses_the_showcase_and_pages_and_goes_back() {
    let mut t = Terminal::new(cat(), Rules::default(), 0, false);
    let lines = "mission m\nanimal Rex\nweapon Rifle\nkill 1 Rex\nkill 1 Raptor\nkill 1 Moa\n";
    t.offer_missions(missions(lines), State::default());
    let entry = t.main_items().iter().position(|&m| m == MainItem::Missions);
    t.act(Action::Pick(entry.unwrap()));
    assert!(t.briefed().is_none());
    t.act(Action::Confirm);
    assert!(t.briefing(false, &facts).is_some());
    t.act(Action::Left);
    assert_eq!(t.brief_show(), 2);
    t.act(Action::Right);
    assert_eq!(t.brief_show(), 0);
    // The hunt's other animals, once the platform tells them.
    assert_eq!(t.brief_wants_extra(), Some(0));
    t.set_brief_extra(vec![extra("Kraken", "Kraken")]);
    assert_eq!(t.brief_wants_extra(), None);
    assert_eq!(t.briefing(false, &facts).unwrap().shows.len(), 4);
    t.act(Action::Left);
    assert_eq!(t.brief_show(), 3);
    t.act(Action::Focus(1));
    t.act(Action::Focus(9));
    assert_eq!(t.brief_show(), 1);
    // One page until the layout says otherwise.
    t.act(Action::Down);
    assert_eq!(t.brief_page(), 0);
    t.set_brief_pages(2);
    t.act(Action::Down);
    assert_eq!(t.brief_page(), 1);
    t.act(Action::Down);
    assert_eq!(t.brief_page(), 0);
    t.act(Action::Up);
    t.set_brief_pages(1);
    assert_eq!(t.brief_page(), 0);
    use crate::dhc::beep::Beep;
    assert_eq!(t.act_beep(Action::Back), Some(Beep::Back));
    assert_eq!(t.screen, Screen::Missions);
    assert_eq!(t.brief_wants_extra(), None);
    // A mission opened again starts on its first dinosaur.
    t.act(Action::Confirm);
    assert_eq!(t.brief_wants_extra(), Some(0));
    assert_eq!(t.brief_show(), 0);
}

#[test]
fn an_unknown_mission_has_no_briefing() {
    let m = Missions {
        list: vec![],
        ..Missions::default()
    };
    assert!(Briefing::new(&m, 0, &cat(), &[], false, &facts).is_none());
    assert!(shows(&m, 3, &cat(), &[]).is_empty());
}
