//! The hunt setup's lists, read from the game's data: maps, animals,
//! weapons and gear with their pictures and texts, and the field manual's
//! specimens. Not needed by the in-hunt settings (`Menu::open_settings`),
//! which build [`Lists::empty`] instead.

use super::*;

/// What the animal list's rows are: the menu's own animals, the roaming
/// add-ons, then the wildlife "All dinos huntable" adds.
#[derive(Default)]
pub(super) struct AnimalRows {
    /// Each row's hunt target bit.
    pub bits: Vec<usize>,
    /// The first row of the wildlife.
    pub wildlife_from: usize,
    /// The poacher's names (lower case), which are never listed.
    pub poachers: Vec<String>,
}

/// What [`Lists::read`] builds from the game's files.
pub(super) struct Lists {
    /// Stock animals are present, so Classic survival can be offered.
    pub classic_survival: bool,
    pub columns: Vec<Column>,
    pub day_texts: Vec<Vec<String>>,
    pub tranq_text: Vec<String>,
    pub fog_text: Vec<String>,
    pub observe_text: Vec<String>,
    pub menu_animals: usize,
    pub animals: AnimalRows,
    pub areas: Vec<PathBuf>,
    pub specimens: specimens::Specimens,
    /// Species metadata indexed by `ctype` for the Trophy Hub.
    pub trophy_species: Vec<TrophySpeciesInfo>,
    /// Token tables resolving saved trophy skins to exact character indices.
    pub trophy_skin_tokens: TrophySkinTokens,
    /// The points a new hunter starts with.
    pub start_points: i32,
}

/// A picture by name in `MENU/PICS`, or by a path from the game folder
/// (`huntdat\\menu\\pics\\x.tga`, as data may give).
fn menu_picture(
    hud: &mut Hud,
    gpu: &Gpu,
    game_dir: &Path,
    pics_dir: Option<&Path>,
    name: &str,
) -> Option<usize> {
    let t = if name.contains(['/', '\\']) {
        c2_formats::tga::parse(&std::fs::read(find_file(game_dir, name)?).ok()?).ok()?
    } else {
        read_tga(pics_dir?, name)?
    };
    let rgba = c2_core::color::image_to_rgba8(&t.pixels, false);
    Some(hud.add_image_filtered(gpu, t.width as u32, t.height as u32, &rgba, true))
}

impl Lists {
    /// No lists: the menu is only a settings screen.
    pub(super) fn empty() -> Self {
        Lists {
            classic_survival: false,
            columns: Vec::new(),
            day_texts: Vec::new(),
            tranq_text: Vec::new(),
            fog_text: Vec::new(),
            observe_text: Vec::new(),
            menu_animals: 0,
            animals: AnimalRows::default(),
            areas: Vec::new(),
            specimens: Default::default(),
            trophy_species: Vec::new(),
            trophy_skin_tokens: TrophySkinTokens::default(),
            start_points: 0,
        }
    }

    /// `dir`: the game's `MENU` folder; `kit_present`: the phone's art is
    /// in use (its pages keep the files' own lines).
    pub(super) fn read(
        gpu: &Gpu,
        hud: &mut Hud,
        (game_dir, huntdat, dir): (&Path, &Path, &Path),
        kit_present: bool,
    ) -> Result<Self> {
        let data = load_res(huntdat).context("reading the game data (is this a game folder?)")?;
        let classic_survival = data
            .characters
            .iter()
            .filter(|d| {
                c2_core::game::classic_identity(
                    d.name.as_deref().unwrap_or(""),
                    d.file.as_deref().unwrap_or(""),
                )
            })
            .count()
            >= 6;
        let pics_dir = find_file(dir, "PICS");
        let txt = find_file(dir, "TXT");
        // The hunt lists: `_MENU.TXT` if the game has one (Modder's Edition
        // Engine), else `_RES.TXT`; see `c2_formats::menu_txt`.
        let mut menu = menu_data(huntdat)?;
        let menu_animals = menu.huntables.len();
        // The phone's hunt setup cuts the pictures of items it has no art
        // for (add-ons') to its cells: kept until that art is made.
        hud.keep_pixels = kit_present;
        // The roaming add-ons' pictures (by menu slot): drawn from their
        // models, as they have none.
        let mut drawn: Vec<Option<usize>> = vec![None; menu_animals];
        // A dialect game's roaming add-ons (no menu slot of their own) are
        // picked as its animals are, in the slots after them; priced as the
        // menu animal with their AI (listed with "All dinos huntable" on).
        let dialect = dialect_res(huntdat);
        if let Some(res) = &dialect {
            let first = menu.huntables.len();
            let roamers = c2_core::mee::roamers(res, first);
            let h = c2_formats::mee::Hunt {
                area: None,
                time: 1,
                picked: Bits::ALL,
            };
            let extras: Vec<_> = roamers
                .iter()
                .filter(|&&(i, _)| c2_core::mee::roamer_visible(res, i))
                .map(|&(i, _)| i)
                .collect();
            let resolved = c2_core::mee::read_picked_anywhere(res, &h, &extras);
            for (i, _) in roamers {
                let b = resolved.tables.characters.get(i).map(|c| &c.block);
                let get = |k: &str| b.and_then(|b| b.get(&[k]));
                let ai = get("ai").map_or(0, c2_formats::res_txt::c_atoi);
                let price = menu.huntables[..first]
                    .iter()
                    .find(|h| h.ai == ai)
                    .map_or(0, |h| h.price);
                drawn.push(
                    resolved
                        .res
                        .characters
                        .get(i)
                        .and_then(|c| c.file.as_deref())
                        .and_then(|f| model_picture(&mut *hud, gpu, huntdat, f)),
                );
                menu.huntables.push(c2_formats::menu_txt::MenuItem {
                    name: get("name")
                        .map_or_else(String::new, |n| n.trim().trim_matches('\'').to_string()),
                    price,
                    ai,
                    pic: None,
                    mass: get("mass").map_or(0.0, c2_formats::res_txt::c_atof),
                    length: get("length").map_or(0.0, c2_formats::res_txt::c_atof),
                });
            }
        }

        let mut view =
            |name: String| menu_picture(&mut *hud, gpu, game_dir, pics_dir.as_deref(), &name);
        // Locations: the `prices` areas whose .MAP exists (slot 6 may be
        // `external.map`), then `.c2map` descriptors; without any `prices`
        // areas, AREA1.. as found.
        let areas_dir = find_file(huntdat, "AREAS");
        let map_of = |stem: &str| find_file(areas_dir.as_deref()?, &format!("{stem}.MAP"));
        if menu.areas.is_empty() {
            for n in 1..=9 {
                if map_of(&format!("area{n}")).is_none() {
                    break;
                }
                menu.areas.push(MenuArea {
                    name: None,
                    project: format!("area{n}"),
                    price: 0,
                    number: Some(n),
                    pic: None,
                    text: None,
                    snow: false,
                });
            }
        }
        if let Some(dir) = areas_dir.as_deref() {
            let mut c2maps: Vec<PathBuf> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("c2map"))
                })
                .collect();
            c2maps.sort();
            for p in c2maps {
                if let Some(a) = std::fs::read(&p)
                    .ok()
                    .and_then(|d| parse_c2map(&String::from_utf8_lossy(&d)))
                {
                    menu.add_c2map(a);
                }
            }
        }
        let mut area_list: Vec<(MenuArea, PathBuf)> = Vec::new();
        for a in &menu.areas {
            let map = map_of(&a.project)
                .or_else(|| (a.number == Some(6)).then(|| map_of("external")).flatten());
            if let Some(m) = map {
                area_list.push((a.clone(), m));
            }
        }
        let areas: Vec<PathBuf> = area_list.iter().map(|(_, m)| m.clone()).collect();
        // A path from the data (`huntdat\\menu\\pics\\x.tga`), from the game folder.
        let game_path = |p: &str| find_file(game_dir, p);
        let mut cols = Vec::new();
        let area_texts: Vec<Vec<String>> = area_list
            .iter()
            .map(|(a, _)| match (&a.text, a.number) {
                (Some(t), _) => game_path(t)
                    .and_then(|p| std::fs::read(p).ok())
                    .map(|d| {
                        String::from_utf8_lossy(&d)
                            .lines()
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default(),
                (None, Some(n)) => read_text(txt.as_deref(), &format!("AREA{n}.TXT")),
                (None, None) => Vec::new(),
            })
            .collect();
        cols.push(Column {
            scroll: 0,
            order: Vec::new(),
            rect: (12.0, 376.0, 182.0, 170.0),
            names: area_list
                .iter()
                .zip(&area_texts)
                .enumerate()
                .map(|(i, ((a, _), t))| {
                    a.name
                        .clone()
                        .or_else(|| t.first().filter(|l| !l.is_empty()).cloned())
                        .unwrap_or_else(|| {
                            c2_core::text::trf(c2_core::text::Key::MainMenuArea, &[&(i + 1)])
                        })
                })
                .collect(),
            prices: area_list.iter().map(|(a, _)| a.price).collect(),
            pics: area_list
                .iter()
                .map(|(a, _)| match (&a.pic, a.number) {
                    (Some(p), _) => view(p.clone()),
                    (None, Some(n)) => view(format!("AREA{n}.TGA")),
                    (None, None) => None,
                })
                .collect(),
            texts: area_texts.clone(),
            texts_us: area_texts.clone(),
        });
        // What the game's own lists decide, before the wildlife joins them.
        let start_points = menu.start_points();
        let homes = hunt_homes(huntdat, &menu, &areas);
        let mut dino_texts_m = dino_texts(&menu.huntables, txt.as_deref(), false);
        let mut dino_texts_us = dino_texts(&menu.huntables, txt.as_deref(), true);
        let wildlife_from = menu.huntables.len();
        let mut bits: Vec<usize> = (0..wildlife_from).map(|k| k + 10).collect();
        let wildlife = c2_core::all_huntable::wildlife(dialect.as_ref(), &data, wildlife_from);
        let resolved = dialect.as_ref().map(|res| {
            let h = c2_formats::mee::Hunt {
                area: None,
                time: 1,
                picked: Bits::ALL,
            };
            let chars: Vec<usize> = wildlife.iter().map(|w| w.char).collect();
            c2_core::mee::read_picked_anywhere(res, &h, &chars).res
        });
        let characters = &resolved.as_ref().unwrap_or(&data).characters;
        for w in wildlife {
            let Some((item, file)) = wildlife_item(w, characters) else {
                continue;
            };
            drawn.push(file.and_then(|f| model_picture(&mut *hud, gpu, huntdat, &f)));
            dino_texts_m.push(c2_core::fallback_text::lines(&item, false));
            dino_texts_us.push(c2_core::fallback_text::lines(&item, true));
            menu.huntables.push(item);
            bits.push(w.target);
        }
        let animals = AnimalRows {
            bits,
            wildlife_from,
            poachers: c2_core::all_huntable::poacher_names(characters),
        };
        let mut view =
            |name: String| menu_picture(&mut *hud, gpu, game_dir, pics_dir.as_deref(), &name);
        // Huntables by menu slot (slot n = `DINOn+1.TGA` unless `pic` says).
        let dinos: Vec<String> = menu.huntables.iter().map(|d| d.name.clone()).collect();
        cols.push(Column {
            scroll: 0,
            order: Vec::new(),
            rect: (210.0, 376.0, 184.0, 170.0),
            prices: menu.huntables.iter().map(|d| d.price).collect(),
            pics: menu
                .huntables
                .iter()
                .enumerate()
                .map(|(k, d)| match &d.pic {
                    Some(p) => view(p.clone()),
                    // A roaming add-on has no picture: one drawn from its model.
                    None if k >= menu_animals => drawn.get(k).copied().flatten(),
                    None => view(format!("DINO{}.TGA", k + 1)),
                })
                .collect(),
            texts: dino_texts_m.clone(),
            texts_us: dino_texts_us.clone(),
            names: dinos,
        });
        let weapons: Vec<String> = menu.weapons.iter().map(|w| w.name.clone()).collect();
        let wtexts: Vec<Vec<String>> = (1..=weapons.len())
            .map(|n| read_text(txt.as_deref(), &format!("WEAPON{n}.TXT")))
            .collect();
        cols.push(Column {
            scroll: 0,
            order: Vec::new(),
            rect: (410.0, 376.0, 184.0, 170.0),
            prices: menu.weapons.iter().map(|w| w.price).collect(),
            pics: (1..=weapons.len())
                .map(|n| view(format!("WEAPON{n}.TGA")))
                .collect(),
            texts: wtexts.clone(),
            texts_us: wtexts.clone(),
            names: weapons,
        });
        let etexts: Vec<Vec<String>> = EQUIPMENT
            .iter()
            .map(|(_, f)| read_text(txt.as_deref(), f))
            .collect();
        cols.push(Column {
            scroll: 0,
            order: Vec::new(),
            rect: (610.0, 376.0, 184.0, 170.0),
            names: EQUIPMENT.iter().map(|(n, _)| n.to_string()).collect(),
            prices: (0..4)
                .map(|i| menu.accessory_prices.get(i).copied().unwrap_or(0))
                .collect(),
            pics: (1..=4).map(|n| view(format!("EQUIP{n}.TGA"))).collect(),
            texts: etexts.clone(),
            texts_us: etexts,
        });
        for (name, price, help, pic) in [
            (
                c2_core::text::tr(c2_core::text::Key::MainMenuNightVision),
                150,
                c2_core::text::tr(c2_core::text::Key::MainMenuCosts150PointsNTogglesNightVis),
                // Some games (the mobile ones) ship its picture.
                Some("EQUIP_NV.TGA"),
            ),
            (
                c2_core::text::tr(c2_core::text::Key::MainMenuFlashlight),
                15,
                c2_core::text::tr(c2_core::text::Key::MainMenuCosts15PointsLTogglesTheFlashl),
                None,
            ),
            (
                c2_core::text::tr(c2_core::text::Key::MainMenuAdvancedBinoculars),
                ADVANCED_BINOCULARS_PRICE,
                c2_core::text::tr(c2_core::text::Key::MainMenuCosts40PointsThroughTheBinocula),
                None,
            ),
            (
                c2_core::text::tr(c2_core::text::Key::MainMenuScubaGear),
                SCUBA_PRICE,
                c2_core::text::tr(c2_core::text::Key::MainMenuCosts30PointsDiveAndSwimFaster),
                None,
            ),
        ] {
            let gear = &mut cols[3];
            gear.names.push(name.into());
            gear.prices.push(price);
            gear.pics.push(pic.and_then(|f| view(f.to_string())));
            gear.texts.push(vec![name.into(), help.into()]);
            gear.texts_us.push(vec![name.into(), help.into()]);
        }
        // Slotted add-ons can omit their menu art too. Render a portrait
        // from the same resolved model the hunt loads in that case.
        if let Some(res) = &dialect {
            let h = c2_formats::mee::Hunt {
                area: None,
                time: 1,
                picked: Bits::ALL,
            };
            let resolved = c2_core::mee::read_picked_anywhere(res, &h, &[]);
            // An active species registry names each slot's default variant.
            let registry = crate::species_play::active_registry(huntdat);
            if let Some(c) = cols.get_mut(1) {
                for (i, pic) in c.pics.iter_mut().enumerate().filter(|(_, p)| p.is_none()) {
                    let def = registry
                        .as_ref()
                        .and_then(|p| crate::species_play::default_for_slot(p, i))
                        .and_then(|k| resolved.res.characters.get(k))
                        .or_else(|| {
                            resolved.res.characters.iter().find(|d| {
                                d.name
                                    .as_deref()
                                    .is_some_and(|n| n.eq_ignore_ascii_case(&c.names[i]))
                            })
                        });
                    *pic = def
                        .and_then(|d| d.file.as_deref())
                        .and_then(|f| model_picture(&mut *hud, gpu, huntdat, f));
                }
            }
        }
        // Each huntable's points, from its `_RES.TXT` entry as when picked
        // (descriptions differ between games; this is what the hunt scores).
        let scores = hunt_scores(huntdat, &menu);
        if let Some(c) = cols.get_mut(1) {
            for (k, sc) in scores.iter().enumerate() {
                let Some(sc) = sc else { continue };
                // Whole points, as the hunt adds them.
                let line =
                    c2_core::text::trf(c2_core::text::Key::InHuntScoreWhenKilled, &[&(*sc as i32)]);
                for t in [c.texts.get_mut(k), c.texts_us.get_mut(k)]
                    .into_iter()
                    .flatten()
                {
                    t.push(String::new());
                    t.push(line.clone());
                }
            }
        }
        // Where each comes from (combined games: an animal's own game's
        // maps). Picked, it comes on any map (`spawn_picked_anywhere`).
        if let (Some(h), Some(c)) = (&homes, cols.get_mut(1)) {
            let area_names: Vec<String> = area_list
                .iter()
                .map(|(a, _)| a.name.clone().unwrap_or_else(|| a.project.clone()))
                .collect();
            for (k, list) in h.iter().enumerate() {
                if list.len() == areas.len() {
                    continue;
                }
                let names: Vec<&str> = list
                    .iter()
                    .filter_map(|&a| area_names.get(a).map(String::as_str))
                    .collect();
                let line = if names.is_empty() {
                    c2_core::text::tr(c2_core::text::Key::MainMenuNormallyUnlicensedOnNoMapSSpaw)
                        .to_string()
                } else {
                    c2_core::text::trf(c2_core::text::Key::MainMenuNativeTo, &[&names.join(", ")])
                };
                for t in [c.texts.get_mut(k), c.texts_us.get_mut(k)]
                    .into_iter()
                    .flatten()
                {
                    t.push(String::new());
                    t.push(line.clone());
                }
            }
        }
        // The field manual's files (the terminal's specimen database).
        let specimens = specimens::Specimens::read(specimens::Sources {
            huntdat,
            data: &data,
            menu: &menu,
            dialect: dialect.as_ref(),
            menu_animals,
            wildlife_from: animals.wildlife_from,
            scores: &scores,
            homes: homes.as_deref(),
            areas: &areas,
            texts: dino_texts_m,
            texts_us: dino_texts_us,
            area_texts,
            arm_texts: wtexts,
        });
        // Rows by price (stable, so equal prices keep their order); the
        // equipment keeps its fixed order.
        for (ci, c) in cols.iter_mut().enumerate() {
            c.order = (0..c.names.len()).collect();
            if ci < 3 {
                c.order
                    .sort_by_key(|&i| c.prices.get(i).copied().unwrap_or(0));
            }
        }
        // Wrap descriptions to the info panel (the phone's pages keep the
        // files' own lines, as the phone does).
        let info_w = 340.0;
        for c in cols.iter_mut().filter(|_| !kit_present) {
            for t in c.texts.iter_mut().chain(c.texts_us.iter_mut()) {
                *t = wrap(hud, 12.0, info_w, t);
            }
        }
        let day_texts = (1..=3)
            .map(|n| {
                wrap(
                    hud,
                    12.0,
                    info_w,
                    &read_text(txt.as_deref(), &format!("DAY{n}.NFO")),
                )
            })
            .collect();
        let tranq_text = wrap(hud, 12.0, info_w, &read_text(txt.as_deref(), "TRANQ.NFO"));
        let fog_text = wrap(
            hud,
            12.0,
            info_w,
            &[
                c2_core::text::tr(c2_core::text::Key::MainMenuFog2).to_string(),
                String::new(),
                c2_core::text::tr(c2_core::text::Key::MainMenuRegardlessOfRenderDistanceThisO)
                    .to_string(),
            ],
        );
        let observe_text = wrap(hud, 12.0, info_w, &read_text(txt.as_deref(), "OBSERVE.NFO"));
        let trophy_species = data
            .characters
            .iter()
            .enumerate()
            .map(|(idx, def)| {
                let name = def
                    .name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| {
                        c2_core::text::trf(c2_core::text::Key::TrophyArchiveSpeciesNumber, &[&idx])
                    });
                let dino_col = cols.get(1);
                let pic = dino_col
                    .and_then(|c| {
                        c.names
                            .iter()
                            .position(|n| n.trim().eq_ignore_ascii_case(name.trim()))
                            .and_then(|k| c.pics.get(k).copied().flatten())
                    })
                    .or_else(|| {
                        let ai = def.ai?;
                        if ai >= 10 {
                            dino_col?.pics.get((ai - 10) as usize).copied().flatten()
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        let p = def.pic.as_ref()?;
                        menu_picture(&mut *hud, gpu, game_dir, pics_dir.as_deref(), p)
                    });
                TrophySpeciesInfo {
                    name,
                    mass: def.mass.unwrap_or(0.0),
                    length: def.length.unwrap_or(0.0),
                    pic,
                    file: def.file.clone(),
                }
            })
            .collect();
        let mut trophy_skin_tokens = TrophySkinTokens::default();
        if let Some(packed) = crate::species_play::active_registry(huntdat) {
            let reg = crate::species_play::cooked_registry(huntdat, &packed);
            for c in &reg.characters {
                if c.token != 0 {
                    trophy_skin_tokens.registry.push((c.token, c.index));
                }
                for &alias in &c.aliases {
                    if alias != 0 {
                        trophy_skin_tokens.registry.push((alias, c.index));
                    }
                }
            }
            for m in reg
                .groups
                .iter()
                .flat_map(|g| &g.members)
                .filter(|m| m.identity && m.token != 0)
            {
                trophy_skin_tokens.registry.push((m.token, m.index));
            }
        }
        if let Some(packed) = find_file(huntdat, "VARIANTS.TOML")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| toml::from_str::<c2_mods::variants::Packed>(&t).ok())
        {
            for m in packed.groups.iter().flat_map(|g| &g.members) {
                if m.token != 0 {
                    trophy_skin_tokens.variants.push((m.token, m.index));
                }
            }
        }
        Ok(Lists {
            classic_survival,
            columns: cols,
            day_texts,
            tranq_text,
            fog_text,
            observe_text,
            menu_animals,
            animals,
            areas,
            specimens,
            trophy_species,
            trophy_skin_tokens,
            start_points,
        })
    }
}
