//! Every primitive the DHC OS menus draw that a theme can replace.

/// Declares [`Slot`] with each slot's template size, insets and notes.
macro_rules! slots {
    ($($name:ident: $id:literal, $cat:literal, ($w:literal, $h:literal),
       ($l:literal, $t:literal, $r:literal, $b:literal), $state:literal,
       $screens:literal, $notes:literal;)*) => {
        /// One replaceable primitive.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Slot { $($name,)* }

        /// What the template and the manifest say of a slot.
        #[derive(Clone, Copy, Debug)]
        pub struct Info {
            /// The key under `[sprites]` in `theme.toml`.
            pub id: &'static str,
            pub category: &'static str,
            /// The template's size and 9-slice insets, atlas pixels.
            pub size: (u32, u32),
            pub slice: [u32; 4],
            pub state: &'static str,
            pub screens: &'static str,
            pub notes: &'static str,
        }

        impl Slot {
            /// Every slot, in the order of their indices.
            pub const ALL: &'static [Slot] = &[$(Slot::$name,)*];

            /// Drawn only by the Advanced DHC OS UI, so it is not on the
            /// regular sheet.
            pub fn advanced_only(self) -> bool {
                matches!(self, Slot::PanelPlain | Slot::Stand)
            }

            pub fn info(self) -> Info {
                match self {
                    $(Slot::$name => Info {
                        id: $id,
                        category: $cat,
                        size: ($w, $h),
                        slice: [$l, $t, $r, $b],
                        state: $state,
                        screens: $screens,
                        notes: $notes,
                    },)*
                }
            }
        }
    };
}

slots! {
    Background: "background", "screen", (512, 384), (0, 0, 0, 0), "idle",
        "all", "Fills the whole window, replacing the background colour";
    Vignette: "vignette", "screen", (512, 384), (0, 0, 0, 0), "idle",
        "all", "Drawn over the background; no built-in equivalent";
    Scrim: "scrim", "screen", (128, 128), (0, 0, 0, 0), "idle",
        "dialogs;keyboard;options;trophy hub", "The dim layer behind a dialog";
    TopBar: "top_bar", "screen", (512, 68), (16, 16, 16, 16), "idle",
        "all", "Behind the top line; no built-in equivalent";
    FooterBar: "footer_bar", "screen", (512, 68), (16, 16, 16, 16), "idle",
        "all", "Behind the status line; no built-in equivalent";
    Divider: "divider", "screen", (256, 16), (16, 0, 16, 0), "idle",
        "all", "Horizontal rules, drawn at this sprite's height centred on the line";

    Panel: "panel", "panel", (192, 192), (24, 24, 24, 24), "idle",
        "main;setup;specimen index;specimen file;options;records;briefing;multiplayer;trophy hub",
        "Framed panels and boxes";
    PanelPlain: "panel_plain", "panel", (192, 192), (24, 24, 24, 24), "idle",
        "advanced setup;advanced briefing;advanced trophy hub", "Borderless panels";
    Modal: "modal", "panel", (192, 192), (32, 32, 32, 32), "idle",
        "dialogs;keyboard;key binding;unlock;trophy hub", "Dialog boxes";
    SpecimenCard: "specimen_card", "frame", (192, 192), (32, 32, 32, 32), "idle",
        "briefing", "The dinosaur's panel";
    WeaponCard: "weapon_card", "frame", (192, 192), (24, 24, 24, 24), "idle",
        "briefing", "The guns' panel";
    MinimapCard: "minimap_card", "frame", (192, 192), (24, 24, 24, 24), "idle",
        "briefing", "Behind the map with its start and exit points";
    PictureFrame: "picture_frame", "frame", (192, 192), (16, 16, 16, 16), "idle",
        "setup;specimen index;specimen file;world stage",
        "Over the border of a picture: keep the middle transparent";
    FocusFrame: "focus_frame", "frame", (192, 64), (12, 12, 12, 12), "focus",
        "options;specimen index;skin box", "Around the focused control: keep the middle transparent";
    Stand: "stand", "frame", (384, 384), (0, 0, 0, 0), "idle",
        "advanced setup;advanced briefing;advanced trophy hub", "The pedestal under a 3D model";

    Field: "field", "field", (256, 64), (12, 12, 12, 12), "idle",
        "search;multiplayer", "A text field";
    FieldFocus: "field_focus", "field", (256, 64), (12, 12, 12, 12), "focus",
        "hunter id;keyboard;search;multiplayer", "A text field being typed into";

    Tab: "tab", "tab", (192, 64), (16, 16, 16, 16), "idle",
        "setup;missions;specimen index;options;trophy hub", "Tabs and filter chips";
    TabHover: "tab_hover", "tab", (192, 64), (16, 16, 16, 16), "hover",
        "setup;specimen index;options;trophy hub", "A tab under the pointer";
    TabActive: "tab_active", "tab", (192, 64), (16, 16, 16, 16), "active",
        "setup;missions;specimen index;options;trophy hub", "The shown tab; text_active is written on it";

    Row: "row", "row", (256, 64), (12, 12, 12, 12), "idle",
        "trophy hub;multiplayer", "A list row";
    RowAlt: "row_alt", "row", (256, 64), (12, 12, 12, 12), "idle",
        "trophy hub", "Every other list row";
    RowHover: "row_hover", "row", (256, 64), (12, 12, 12, 12), "hover",
        "trophy hub", "A list row under the pointer";
    RowFocus: "row_focus", "row", (256, 64), (12, 12, 12, 12), "focus",
        "main;survival;setup;specimen index;specimen file;records;equipment;multiplayer;trophy hub",
        "The focused or selected row; text_active is written on it";
    MissionRow: "mission_row", "row", (512, 128), (16, 16, 16, 16), "idle",
        "missions", "A mission";
    MissionRowFocus: "mission_row_focus", "row", (512, 128), (16, 16, 16, 16), "focus",
        "missions", "The focused mission";
    Card: "card", "card", (192, 192), (24, 24, 24, 24), "idle",
        "trophy hub", "A trophy room's card";
    CardHover: "card_hover", "card", (192, 192), (24, 24, 24, 24), "hover",
        "trophy hub", "A card under the pointer";

    Primary: "button_primary", "button", (256, 64), (16, 16, 16, 16), "idle",
        "setup;advanced setup;briefing;trophy hub", "Red call to action (deploy, start, delete)";
    PrimaryHover: "button_primary_hover", "button", (256, 64), (16, 16, 16, 16), "hover",
        "setup;advanced setup;briefing;trophy hub", "";
    PrimaryDisabled: "button_primary_disabled", "button", (256, 64), (16, 16, 16, 16), "disabled",
        "setup;advanced setup;briefing", "";
    Secondary: "button_secondary", "button", (256, 64), (16, 16, 16, 16), "idle",
        "advanced setup;dialogs;multiplayer;trophy hub", "Action button (observer probe, save, view)";
    SecondaryHover: "button_secondary_hover", "button", (256, 64), (16, 16, 16, 16), "hover",
        "advanced setup;dialogs;multiplayer;trophy hub", "";
    Neutral: "button_neutral", "button", (256, 64), (16, 16, 16, 16), "idle",
        "all", "Back, next and other plain buttons";
    NeutralHover: "button_neutral_hover", "button", (256, 64), (16, 16, 16, 16), "hover",
        "all", "";
    NeutralDisabled: "button_neutral_disabled", "button", (256, 64), (16, 16, 16, 16), "disabled",
        "dialogs;compact setup", "";

    BarTrack: "bar_track", "bar", (256, 32), (8, 8, 8, 8), "idle",
        "budget;loading;retrieval;missions;senses;trophy hub", "A progress or capacity bar's track";
    BarFill: "bar_fill", "bar", (256, 32), (8, 8, 8, 8), "idle",
        "budget;loading;retrieval;trophy hub", "The filled part";
    BarFillFull: "bar_fill_full", "bar", (256, 32), (8, 8, 8, 8), "full",
        "budget;trophy hub", "The filled part when full or nearly spent";
    ScrollTrack: "scroll_track", "bar", (48, 192), (0, 12, 0, 12), "idle",
        "missions;item sheet;multiplayer;trophy hub", "A scrollbar's track";
    ScrollThumb: "scroll_thumb", "bar", (48, 192), (0, 12, 0, 12), "idle",
        "missions;item sheet;multiplayer;trophy hub", "A scrollbar's thumb";

    ArrowLeft: "arrow_left", "arrow", (96, 192), (0, 0, 0, 0), "idle",
        "advanced setup;briefing;advanced trophy hub", "Carousel arrow, in place of <";
    ArrowLeftHover: "arrow_left_hover", "arrow", (96, 192), (0, 0, 0, 0), "hover",
        "advanced setup;briefing;advanced trophy hub", "";
    ArrowRight: "arrow_right", "arrow", (96, 192), (0, 0, 0, 0), "idle",
        "advanced setup;briefing;advanced trophy hub", "Carousel arrow, in place of >";
    ArrowRightHover: "arrow_right_hover", "arrow", (96, 192), (0, 0, 0, 0), "hover",
        "advanced setup;briefing;advanced trophy hub", "";
    ArrowUp: "arrow_up", "arrow", (96, 96), (0, 0, 0, 0), "idle",
        "multiplayer;trophy hub", "List scroll up, in place of ^";
    ArrowDown: "arrow_down", "arrow", (96, 96), (0, 0, 0, 0), "idle",
        "multiplayer;trophy hub", "List scroll down, in place of v";
}

impl Slot {
    pub fn index(self) -> usize {
        self as usize
    }

    /// The slot called `id`.
    pub fn find(id: &str) -> Option<Slot> {
        Slot::ALL.iter().copied().find(|s| s.info().id == id)
    }
}
