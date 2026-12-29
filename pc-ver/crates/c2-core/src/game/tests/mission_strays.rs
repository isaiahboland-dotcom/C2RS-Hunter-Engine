#[cfg(not(feature = "std"))]
use alloc::{format, vec};

use c2_formats::mee::Hunt as Pick;
use c2_formats::mission::RosterFilter;
use c2_formats::res_txt::ResTxt;

use super::*;
use crate::dino::variants::Variant;

fn entry(name: &str, ai: i32, extra: &str) -> String {
    format!("{{\n name = '{name}'\n file = '{name}.car'\n ai = {ai}\n health = 9\n{extra}\n}}\n")
}

fn parse(text: &str) -> ResTxt {
    ResTxt::parse(text).unwrap_or_else(|e| panic!("{e}"))
}

/// An original game: the hunter, five small animals, a brachiosaur and the
/// seven species from AI 10 on, then one of AI 17.
fn original() -> ResData {
    let mut text = String::from("characters {\n");
    text += &entry("Hunter", 0, "");
    for i in 1..=6 {
        text += &entry(&format!("Small{i}"), i, "");
    }
    for i in 10..=17 {
        text += &entry(&format!("Big{i}"), i, "");
    }
    text += "}\n.\n";
    parse(&text).to_data()
}

fn names(g: Ground, plan: &MissionPlan) -> Vec<String> {
    g.strays(plan).into_iter().map(|s| s.name).collect()
}

fn ground<'a>(species: Vec<Species>, targets: &[usize], rules: &'a Rules) -> Ground<'a> {
    Ground {
        species,
        tables: None,
        targets: targets.iter().copied().collect(),
        unpicked: true,
        rules,
        stem: "area1",
        eco: None,
        placed: &[],
    }
}

#[test]
fn an_original_game_draws_from_seven_species_whatever_is_picked() {
    let res = original();
    let rules = Rules::default();
    let plan = MissionPlan::default();
    let got = names(ground(characters(&res, |_| true), &[10, 12], &rules), &plan);
    // The small animals and the brachiosaur are background; AI 17 comes only
    // when picked.
    assert_eq!(got, ["Big11", "Big13", "Big14", "Big15", "Big16"]);
    // A console loads only some of the models.
    let few = characters(&res, |i| i <= 8);
    assert_eq!(names(ground(few, &[10], &rules), &plan), ["Big11"]);
    // "Secret dinosaurs" at none.
    let g = Ground {
        unpicked: false,
        ..ground(characters(&res, |_| true), &[10], &rules)
    };
    assert!(names(g, &plan).is_empty());
}

#[test]
fn what_the_platform_places_itself_is_told_too() {
    let res = original();
    let rules = Rules::default();
    let g = Ground {
        unpicked: false,
        placed: &[1, 14],
        ..ground(characters(&res, |i| i != 13), &[10], &rules)
    };
    // The small animal is background all the same.
    assert_eq!(names(g, &MissionPlan::default()), ["Big17"]);
}

#[test]
fn a_roster_bars_the_wildlife_but_not_the_instances_secrets() {
    let res = original();
    let rules = Rules::parse(b"secret 2 * Big17\nsecret 1 area2 Big16\n");
    assert_eq!(rules.secrets.len(), 2, "{rules:?}");
    let plan = MissionPlan {
        roster: Some(RosterFilter::Whitelist(vec![
            "Big10".into(),
            "Big13".into(),
        ])),
        ..MissionPlan::default()
    };
    let got = names(ground(characters(&res, |_| true), &[10], &rules), &plan);
    assert_eq!(got, ["Big13", "Big17"]);
}

const TABLES: &str = "spawntable {\n\
    spawngroup {\n spawnmin = 1\n spawnmax = 2\n }\n\
    spawngroup {\n spawnmin = 0\n spawnmax = 0\n }\n}\n";

fn spawns(group: i32) -> String {
    format!(" spawninfo {{\n spawngroup = {group}\n spawnratio = 1\n }}\n")
}

fn dialect() -> ResTxt {
    let slot = |n: i32, group: i32| format!(" menuSlot = {n}\n{}", spawns(group));
    parse(&format!(
        "{TABLES}characters {{\n{}{}{}{}{}{}{}{}}}\n.\n",
        entry("Hunter", 0, ""),
        entry("Rex", 18, &slot(0, 0)),
        entry("Raptor", 13, &slot(1, 0)),
        entry("Moa", 12, &slot(2, 1)),
        entry("Titan", 20, &slot(-1, 0)),
        entry("Fish", 32, &spawns(0)),
        entry("Mosasaurus", 33, &spawns(0)),
        entry("Gull", 3, &spawns(0)),
    ))
}

fn table_strays(change: impl Fn(&mut Vec<Species>)) -> Vec<String> {
    let h = Pick {
        area: Some(1),
        time: 1,
        picked: Bits::bit(0),
    };
    let m = crate::mee::read_hunt(&dialect(), &h, &[]);
    let mut species = characters(&m.res, |_| true);
    crate::mee::tune(&mut species, &m.tables);
    change(&mut species);
    let rules = Rules::default();
    let g = Ground {
        tables: Some(&m.tables),
        ..ground(species, &[10], &rules)
    };
    names(g, &MissionPlan::default())
}

#[test]
fn a_dialect_game_brings_what_its_tables_spawn_here() {
    // The Moa's group places none; the fish and the gull are background.
    assert_eq!(table_strays(|_| {}), ["Raptor", "Titan", "Mosasaurus"]);
}

#[test]
fn the_skins_of_an_animal_count_as_the_animal() {
    let group = |owner: usize, choices: Vec<(usize, f64)>| Variant {
        owner,
        token: 1,
        skin: String::new(),
        choices,
        registry: true,
        own_spawns: false,
    };
    // The Titan is a skin of the Raptor, which spawns for both.
    let got = table_strays(|s| {
        s[2].variant = Some(group(2, vec![(2, 0.5), (4, 0.5)]));
        s[4].variant = Some(group(2, Vec::new()));
    });
    assert_eq!(got, ["Raptor", "Mosasaurus"]);
    // An animal the recipe left out never spawns.
    let got = table_strays(|s| s[2].variant = Some(group(2, Vec::new())));
    assert_eq!(got, ["Titan", "Mosasaurus"]);
}
