//! How a unit (an instrument or an effect) describes itself. The screens draw every knob from this and know no
//! parameter by heart; the engine reads the same list to know which number of a unit is which.
use serde::Serialize;

/// A text in both languages of the program.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Text {
    pub es: String,
    pub en: String,
}
pub fn text(es: &str, en: &str) -> Text {
    Text { es: es.to_string(), en: en.to_string() }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Curve {
    Lin,
    /// The knob moves in equal ratios: for frequencies and times.
    Log,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Param {
    /// Never changes its meaning once a version is out: projects and presets name parameters by it.
    pub id: &'static str,
    pub name: Text,
    /// Which box of the panel it belongs in: "osc1", "filter", "amp" ...
    pub group: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// "Hz", "s", "dB", "st" (semitones), "ct" (cents), "oct", or "" for a share (0 to 1) and for plain numbers.
    pub unit: &'static str,
    pub curve: Curve,
    /// A list to choose from: the value is the index.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Text>,
    /// Whole numbers only (a number of voices, an octave). Choices are always whole.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    /// Where the top of an automation line stands, when that is not `max`. An automation point is a share of the
    /// range, so a range that grows would give every old point another meaning: a list that got longer keeps its
    /// old end here, and lines reach the entries up to it.
    #[serde(rename = "autoMax", skip_serializing_if = "Option::is_none")]
    pub auto_max: Option<f32>,
    /// A long list of choices sorted into short ones, for the screens: each set names some of the choices.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<ChoiceSet>,
}

/// Some choices of a list under one name: "Kicks" holds the kick models.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChoiceSet {
    pub name: Text,
    pub items: Vec<u32>,
}

impl Param {
    #[allow(clippy::too_many_arguments)]
    pub fn new(id: &'static str, es: &str, en: &str, group: &'static str, min: f32, max: f32, default: f32, unit: &'static str, curve: Curve, choices: &[(&str, &str)]) -> Param {
        let choices: Vec<Text> = choices.iter().map(|(es, en)| text(es, en)).collect();
        // "n" marks a whole number without it showing as a unit.
        let (unit, whole) = if unit == "n" { ("", true) } else { (unit, !choices.is_empty()) };
        Param { id, name: text(es, en), group, min, max, default, unit, curve, choices, whole, auto_max: None, sets: Vec::new() }
    }
    /// A value of a project or a preset, brought into what the unit can work with.
    pub fn clean(&self, v: f32) -> f32 {
        let v = if v.is_finite() { v.clamp(self.min, self.max) } else { self.default };
        if self.whole { v.round() } else { v }
    }
    /// From a place on the knob, 0 to 1, to the value: what an automation point means.
    pub fn at(&self, unit: f32) -> f32 {
        let u = unit.clamp(0.0, 1.0);
        let max = self.auto_max.unwrap_or(self.max);
        let v = if self.curve == Curve::Log && self.min > 0.0 { self.min * (max / self.min).powf(u) } else { self.min + (max - self.min) * u };
        self.clean(v)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unit {
    pub kind: &'static str,
    pub name: Text,
    pub what: Text,
    /// "instrument" or "effect".
    pub group: &'static str,
    /// For effects: how much of it a new slot should mix in. A reverb at 1 would drown its strip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mix: Option<f32>,
    pub params: Vec<Param>,
}

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Preset {
    pub id: String,
    pub kind: String,
    pub name: TextIn,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub params: std::collections::BTreeMap<String, f32>,
    /// Where a musician looks for it: the id of a `Group` of the catalog, like "drums.kicks" or "bass.sub".
    #[serde(default)]
    pub group: String,
    /// The pack of recordings it plays (`multi` only). The channel made from it carries the same id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
    /// Who made its recordings, their licence and where they come from, to show with the sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit: Option<String>,
}
/// A shelf of the sound browser. An id with a dot is a shelf inside another one: "drums.kicks" stands in "drums".
/// The order of the catalog's list is the order the screens show.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Group {
    pub id: String,
    pub name: TextIn,
    /// Other words people look for it by, in any language: "hi-hat" for the hats.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
}

/// A text as a search compares it: small letters, no accents, no hyphens, so that "bateria" finds "Batería"
/// and "hihat" finds "hi-hat".
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => Some('a'),
            'é' | 'è' | 'ë' | 'ê' => Some('e'),
            'í' | 'ì' | 'ï' | 'î' => Some('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => Some('o'),
            'ú' | 'ù' | 'ü' | 'û' => Some('u'),
            'ñ' => Some('n'),
            'ç' => Some('c'),
            '-' | '_' | '\u{301}' | '\u{303}' | '\u{308}' => None,
            c => Some(c),
        })
        .collect()
}
impl Group {
    /// The shelf it stands in, if any.
    pub fn parent(&self) -> Option<&str> {
        self.id.rsplit_once('.').map(|(parent, _)| parent)
    }
}
/// `Text` as it stands in the preset files.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct TextIn {
    pub es: String,
    pub en: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Catalog {
    pub units: Vec<Unit>,
    /// The shelves the presets are sorted into, in the order to show them.
    pub groups: Vec<Group>,
    pub presets: Vec<Preset>,
}
impl Catalog {
    pub fn unit(&self, kind: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.kind == kind)
    }
}

/// Numbers the names of a unit's parameters: `A = 0, B = 1, ...`.
#[macro_export]
macro_rules! count_up {
    ($n:expr;) => {};
    ($n:expr; $head:ident $($tail:ident)*) => {
        pub const $head: usize = $n;
        $crate::count_up!($n + 1; $($tail)*);
    };
}

/// Writes a unit's parameters once and gets both the list for the catalog and a constant for each, so that the
/// sound code can never read the wrong place.
///
/// `NAME = "id", "español", "English", "group", min, max, default, "unit", Lin|Log [, [("opción", "choice"), ...]];`
#[macro_export]
macro_rules! params {
    ($( $c:ident = $id:literal, $es:literal, $en:literal, $group:literal, $min:expr, $max:expr, $def:expr, $unit:literal, $curve:ident $(, [$(($ces:literal, $cen:literal)),+ $(,)?])? ;)+) => {
        $crate::count_up!(0usize; $($c)+);
        pub fn params() -> Vec<$crate::units::spec::Param> {
            vec![$( $crate::units::spec::Param::new($id, $es, $en, $group, $min as f32, $max as f32, $def as f32, $unit, $crate::units::spec::Curve::$curve, &[$($(($ces, $cen)),+)?]) ),+]
        }
    };
}
