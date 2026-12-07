//! Each player's color, given out before the match starts, and how the interface shows them.
//!
//! Colors are the interface's alone: nothing in the simulation reads them, so they can never
//! make two runs of a match differ. Before the match, each player takes a color by their place on
//! their team: Blue's players cool colors, the first of them blue, and Red's warm ones, the first
//! of them red, so that which side a unit is on still reads at a glance. The person then chooses,
//! during the match, between every player in their own color and every ally in one shared ally
//! color (`AllyColors`).

use crate::sim::components::{PlayerId, Team};
use egui::Color32;

/// How a person sees the other players on the field.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum AllyColors {
    /// Every player in the color they were given before the match.
    #[default]
    Unique,
    /// The person's own units in their team's color, and every ally's in one lighter shade of it,
    /// sky beside blue or orange beside red. The other team likewise: its first player in its
    /// color, and the rest in its lighter shade.
    Shared,
}

impl AllyColors {
    pub const fn toggled(self) -> Self {
        match self {
            Self::Unique => Self::Shared,
            Self::Shared => Self::Unique,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Unique => "Ally colors: each their own",
            Self::Shared => "Ally colors: one shared color",
        }
    }
}

/// A player's color, as units wear it on their trim and as the interface draws it.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PlayerColor {
    /// On a unit's trim, in the linear light the scene is drawn in.
    pub trim: [f32; 3],
    /// On the minimap, the score panel, and the map's icons.
    pub ui: Color32,
}

const fn color(trim: [f32; 3], ui: [u8; 3]) -> PlayerColor {
    PlayerColor { trim, ui: Color32::from_rgb(ui[0], ui[1], ui[2]) }
}

/// Most players a team has: a 4v4.
pub const MOST_A_TEAM: usize = 4;

/// Blue's players' colors, in the order they take them: blue, lavender, aqua, and sky. Sky, the
/// allies' shared shade (`BLUE_ALLIES`), comes last, so that in a 2v2 or 3v3 switching to shared
/// colors still shows.
///
/// The eight colors are chosen so that the sides stay apart for colorblind players: Blue's are
/// all blues, which every kind of colorblindness still sees as blue, and Red's are reds,
/// oranges, and yellows, which red-green colorblindness sees as yellows. Every color is bright
/// enough to stand out by 3:1 from fogged land, where its icon's dark keyline does not (tests
/// check both). Until 2026-12-07 Blue's were blue, violet, sea green, and cyan and Red's red,
/// yellow, pink, and orange, of which Red's pink looked like Blue's cyan to the most common
/// red-green colorblindness, and Blue's blue and violet the same as each other.
pub const BLUE_SIDE: [PlayerColor; MOST_A_TEAM] = [
    color([0.20, 0.50, 1.00], [90, 170, 255]),
    color([0.69, 0.54, 1.00], [195, 165, 255]),
    color([0.07, 0.89, 0.81], [40, 235, 220]),
    BLUE_ALLIES,
];

/// Red's players' colors, in the order they take them: red, yellow, ochre, and orange, with its
/// allies' shared shade (`RED_ALLIES`) last, as on Blue's side.
pub const RED_SIDE: [PlayerColor; MOST_A_TEAM] = [
    color([1.00, 0.27, 0.22], [255, 120, 100]),
    color([1.00, 0.79, 0.07], [255, 215, 40]),
    color([0.79, 0.54, 0.20], [215, 165, 80]),
    RED_ALLIES,
];

/// With ally colors shared, every player of Blue's but its first in this lighter shade of its
/// blue (cyan until 2026-12-07).
pub const BLUE_ALLIES: PlayerColor = color([0.48, 0.79, 1.00], [150, 215, 255]);
/// And Red's in this orange.
pub const RED_ALLIES: PlayerColor = color([1.00, 0.45, 0.05], [255, 145, 30]);

const fn shared_shade(team: Team) -> PlayerColor {
    match team {
        Team::Blue => BLUE_ALLIES,
        Team::Red => RED_ALLIES,
    }
}

const fn side(team: Team) -> &'static [PlayerColor; MOST_A_TEAM] {
    match team {
        Team::Blue => &BLUE_SIDE,
        Team::Red => &RED_SIDE,
    }
}

/// A team's own color: its first player's, and the one it shows under its name.
pub const fn team_color(team: Team) -> PlayerColor {
    side(team)[0]
}

/// The colors the players were given before the match, by player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerColors {
    /// By player: their team, and their place on it.
    places: Vec<(Team, usize)>,
}

impl PlayerColors {
    /// Gives each player a color by their place on their team, from the match's players' teams,
    /// by player (`World::players`). The same players are always given the same colors, and no
    /// two players the same one.
    pub fn assign(players: &[Team]) -> Self {
        let mut counts = [0_usize; 2];
        let places = players
            .iter()
            .map(|&team| {
                let place = counts[team.index()];
                counts[team.index()] += 1;
                (team, place)
            })
            .collect();
        Self { places }
    }

    /// The color a player was given.
    pub fn given(&self, player: PlayerId) -> Option<PlayerColor> {
        self.places.get(player.index()).map(|&(team, place)| side(team)[place.min(MOST_A_TEAM - 1)])
    }

    /// How the interface shows each player, with `mode` chosen.
    pub fn shown(&self, mode: AllyColors) -> Palette {
        let by_player = self
            .places
            .iter()
            .map(|&(team, place)| match mode {
                AllyColors::Unique => side(team)[place.min(MOST_A_TEAM - 1)],
                AllyColors::Shared if place > 0 => shared_shade(team),
                AllyColors::Shared => side(team)[0],
            })
            .collect();
        Palette { mode, by_player }
    }
}

/// Each player's color as the interface shows them now, with the person's choice applied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Palette {
    pub mode: AllyColors,
    /// By player. Empty for none given, as in a test: then each team's first player is in its
    /// color and the rest in its lighter shade.
    by_player: Vec<PlayerColor>,
}

impl Palette {
    /// The color of a unit of `team`, owned by `owner` where the viewer knows whose it is, and
    /// `ally`, a player's of its team other than its first.
    pub fn unit(&self, team: Team, owner: Option<PlayerId>, ally: bool) -> PlayerColor {
        owner.and_then(|owner| self.by_player.get(owner.index()).copied()).unwrap_or_else(|| if ally { shared_shade(team) } else { team_color(team) })
    }

    /// A player's color.
    pub fn player(&self, team: Team, player: PlayerId) -> PlayerColor {
        self.by_player.get(player.index()).copied().unwrap_or_else(|| team_color(team))
    }

    fn id() -> egui::Id {
        egui::Id::new("player palette")
    }

    /// Hands the palette to the interface for this frame.
    pub fn store(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(Self::id(), self));
    }

    /// The palette the interface was handed, or none given.
    pub fn of(ctx: &egui::Context) -> Self {
        ctx.data(|data| data.get_temp::<Self>(Self::id())).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_V_TWO: [Team; 4] = [Team::Blue, Team::Red, Team::Blue, Team::Red];

    /// Every player in a match is given a color of their own, before it starts, by their place on
    /// their team; and the same players are given the same ones every time.
    #[test]
    fn every_player_is_given_a_color_of_their_own() {
        let teams: Vec<Team> = (0..8).map(|player| if player % 2 == 0 { Team::Blue } else { Team::Red }).collect();
        let colors = PlayerColors::assign(&teams);
        let given: Vec<PlayerColor> = (0..8).map(|player| colors.given(PlayerId(player)).expect("every player has one")).collect();
        for (one, color) in given.iter().enumerate() {
            for other in &given[one + 1..] {
                assert_ne!(color.ui, other.ui, "no two players share a color");
                assert_ne!(color.trim, other.trim);
            }
        }
        // Each team's first keeps its color, so a 1v1 looks as it always has.
        assert_eq!(given[0], team_color(Team::Blue));
        assert_eq!(given[1], team_color(Team::Red));
        assert_eq!(PlayerColors::assign(&teams), colors);
        // Blue's are cool and Red's warm: more blue than red in each of Blue's, and the reverse.
        for (player, color) in given.iter().enumerate() {
            let [red, _, blue] = color.trim;
            assert_eq!(blue > red, player % 2 == 0, "player {player}'s color reads as their side's");
        }
    }

    /// Unique, an ally is in their own color; shared, every ally is in the one ally shade.
    #[test]
    fn the_person_chooses_unique_or_shared_ally_colors() {
        let teams = [Team::Blue, Team::Red, Team::Blue, Team::Red, Team::Blue, Team::Red];
        let colors = PlayerColors::assign(&teams);
        let unique = colors.shown(AllyColors::Unique);
        let shared = colors.shown(AllyColors::Shared);
        let (you, first_ally, second_ally) = (PlayerId(0), PlayerId(2), PlayerId(4));
        assert_ne!(unique.player(Team::Blue, first_ally), unique.player(Team::Blue, second_ally));
        assert_eq!(shared.player(Team::Blue, first_ally), shared.player(Team::Blue, second_ally));
        assert_eq!(shared.player(Team::Blue, first_ally), BLUE_ALLIES);
        // Even with a single ally, the two differ.
        assert_ne!(unique.player(Team::Blue, first_ally), shared.player(Team::Blue, first_ally));
        // Either way, the person's own stay in their team's color.
        assert_eq!(unique.player(Team::Blue, you), team_color(Team::Blue));
        assert_eq!(shared.player(Team::Blue, you), team_color(Team::Blue));
        assert_eq!(AllyColors::Unique.toggled(), AllyColors::Shared);
        assert_eq!(AllyColors::Shared.toggled(), AllyColors::Unique);
    }

    /// A unit whose owner the viewer does not know, an enemy structure remembered out of sight,
    /// is in its team's color.
    #[test]
    fn a_unit_of_no_known_owner_is_in_its_teams_color() {
        let palette = PlayerColors::assign(&TWO_V_TWO).shown(AllyColors::Unique);
        assert_eq!(palette.unit(Team::Red, None, false), team_color(Team::Red));
        assert_eq!(palette.unit(Team::Red, Some(PlayerId(3)), true), RED_SIDE[1]);
        // With no colors given, the first player's and the shared shade, as before.
        assert_eq!(Palette::default().unit(Team::Blue, Some(PlayerId(2)), true), BLUE_ALLIES);
    }

    /// A color's share of white's light, as the accessibility guidelines (WCAG 2) weigh it.
    fn luminance(color: Color32) -> f64 {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    /// How far two colors stand apart, by the guidelines' measure: 1 for none, 21 for black on
    /// white. Shapes that carry meaning need 3.
    fn contrast(one: Color32, other: Color32) -> f64 {
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// Grounds a map icon sits on, as the screen shows them zoomed out on Scattered Isles: lit
    /// land, lit water, fogged land, fogged water, and the floor off the map.
    const GROUNDS: [(&str, Color32); 5] = [
        ("lit land", Color32::from_rgb(162, 173, 115)),
        ("lit water", Color32::from_rgb(131, 145, 132)),
        ("fogged land", Color32::from_rgb(73, 85, 51)),
        ("fogged water", Color32::from_rgb(28, 72, 92)),
        ("the floor off the map", Color32::from_rgb(29, 33, 30)),
    ];

    /// Every player's map icon stands out from every ground by at least 3:1, by its near-black
    /// keyline or its bright fill, and its near-black mark from its fill.
    #[test]
    fn every_players_icon_stands_out_from_every_ground() {
        let ink = crate::icons::INK;
        for color in BLUE_SIDE.iter().chain(&RED_SIDE).map(|color| color.ui) {
            assert!(contrast(color, ink) >= 4.5, "{color:?}'s mark reads on it");
            for (ground, shade) in GROUNDS {
                let best = contrast(color, shade).max(contrast(ink, shade));
                assert!(best >= 3.0, "{color:?} on {ground}: {best:.2}");
            }
        }
    }

    /// The colors as each kind of colorblindness sees them, at full strength (Machado, Oliveira,
    /// and Fernandes 2009), in CIE L*a*b*, where a distance of about 2 is the least an eye tells.
    fn seen(color: Color32, kind: usize) -> [f64; 3] {
        const KINDS: [[[f64; 3]; 3]; 4] = [
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            // Protanopia, deuteranopia, and tritanopia.
            [[0.152_286, 1.052_583, -0.204_868], [0.114_503, 0.786_281, 0.099_216], [-0.003_882, -0.048_116, 1.051_998]],
            [[0.367_322, 0.860_646, -0.227_968], [0.280_085, 0.672_501, 0.047_413], [-0.011_820, 0.042_940, 0.968_881]],
            [[1.255_528, -0.076_749, -0.178_779], [-0.078_411, 0.930_809, 0.147_602], [0.004_733, 0.691_367, 0.303_900]],
        ];
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        let rgb = [linear(color.r()), linear(color.g()), linear(color.b())];
        let [r, g, b] = KINDS[kind].map(|row| (row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2]).clamp(0.0, 1.0));
        let f = |t: f64| if t > 0.008_856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
        let (x, y, z) = ((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.950_47, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.088_83);
        [116.0 * f(y) - 16.0, 500.0 * (f(x) - f(y)), 200.0 * (f(y) - f(z))]
    }

    fn apart(one: Color32, other: Color32, kind: usize) -> f64 {
        let (one, other) = (seen(one, kind), seen(other, kind));
        ((one[0] - other[0]).powi(2) + (one[1] - other[1]).powi(2) + (one[2] - other[2]).powi(2)).sqrt()
    }

    /// Every one of Blue's colors stays well apart from every one of Red's, to normal sight and
    /// to each kind of colorblindness, and each side's own colors apart from each other to normal
    /// sight and, less, to colorblind sight (where the shared ally colors also help).
    #[test]
    fn the_sides_stay_apart_for_colorblind_players() {
        let names = ["normal sight", "protanopia", "deuteranopia", "tritanopia"];
        for (kind, name) in names.iter().enumerate() {
            for blue in BLUE_SIDE.map(|color| color.ui) {
                for red in RED_SIDE.map(|color| color.ui) {
                    let distance = apart(blue, red, kind);
                    assert!(distance >= 25.0, "{blue:?} and {red:?} with {name}: {distance:.1}");
                }
            }
            for side in [BLUE_SIDE, RED_SIDE] {
                for (index, one) in side.iter().enumerate() {
                    for other in &side[index + 1..] {
                        let distance = apart(one.ui, other.ui, kind);
                        let least = if kind == 0 { 25.0 } else { 3.0 };
                        assert!(distance >= least, "{:?} and {:?} with {name}: {distance:.1}", one.ui, other.ui);
                    }
                }
            }
        }
    }
}
