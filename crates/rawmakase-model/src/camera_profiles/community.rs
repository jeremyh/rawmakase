//! Standard and Filmic for a community camera profile from the catalogue
//! ([`super::catalogue`]), beside the downloaded file itself, which the Profile menu
//! lists as Flat (docs/lightroom-profiles.md#community-camera-profiles).
//!
//! RawTherapee's and ART's profiles measure colour and leave contrast to a later
//! step of their own, so their tone curve is a straight line and they look flat and
//! dark on their own. For such a file, Standard is the same profile with the DNG
//! default tone curve, the one RAWmakase Standard and Adobe Standard have; and Filmic
//! is a restrained film-inspired look over that Standard with a softer highlight
//! shoulder, richer midtone contrast, stronger highlight saturation roll-off and
//! deeper subtractive hues. The base curve replaces the file's in the profile itself
//! rather than coming as a look's curve: a look's curve applies after the profile's
//! tone, channel by channel, and would render differently.
//!
//! Both are built only for a library file that holds a catalogue profile's exact
//! bytes, so a name always means the same rendering. Standard is a camera profile
//! that XMP, presets and raw defaults name ("NIKON Z F Standard"), as they name
//! RAWmakase Standard; Filmic is a look over it with a UUID made from the pinned
//! SHA-256 of the file, so a preset or sidecar that names it finds it again. No
//! imported profile may take either name ([`reserved`]).
use super::{
    CameraProfile,
    catalogue::Entry,
    enhanced::{AmountRange, Enhanced},
    library::MenuEntry,
    open::{self, Band},
};
use crate::color::curve::{CurveLut, ToneCurve};

/// The menu titles of the downloaded file and the two built over it.
pub const FLAT: &str = "Flat";
pub const STANDARD: &str = "Standard";
pub const FILMIC: &str = "Filmic";

/// Identifies a variation's UUID scheme; changing it gives every variation a new
/// UUID, so presets naming the old ones no longer find them.
const UUID_SCHEME: &str = "rawmakase-community-look-v1";

/// Hue bands of the Filmic look, in degrees of linear ProPhoto RGB. Saturated hues
/// gain subtractive depth (slightly lower value) while foliage and purples calm down
/// and skin stays clean.
const FILMIC_BANDS: &[Band] = &[
    // Reds a touch deeper and slightly warmer.
    Band {
        hue: 8.,
        width: 22.,
        shift: 3.,
        saturation: 1.03,
        value: 0.94,
    },
    // Skin stays clean and slightly softer, away from red.
    Band {
        hue: 31.,
        width: 22.,
        shift: 2.,
        saturation: 0.94,
        value: 1.,
    },
    // Yellows warmer, away from lemon-green.
    Band {
        hue: 57.,
        width: 22.,
        shift: -5.,
        saturation: 0.97,
        value: 0.97,
    },
    // Foliage calmer, deeper and slightly more olive-emerald.
    Band {
        hue: 95.,
        width: 35.,
        shift: -6.5,
        saturation: 0.83,
        value: 0.93,
    },
    // Aqua and cyan subtly toward classic film teal-cyan.
    Band {
        hue: 195.,
        width: 24.,
        shift: -5.,
        saturation: 0.96,
        value: 0.96,
    },
    // Sky and blues deeper and cleaner, away from violet.
    Band {
        hue: 238.,
        width: 28.,
        shift: -6.,
        saturation: 0.99,
        value: 0.91,
    },
    // Purples calmer so digital fringes and shadows stay restrained.
    Band {
        hue: 290.,
        width: 26.,
        shift: -4.,
        saturation: 0.89,
        value: 0.96,
    },
];
/// Encoded-sRGB highlight saturation roll-off `(start, strength)` for the Filmic
/// look, letting bright highlights desaturate smoothly toward white.
const FILMIC_HIGHLIGHT_ROLLOFF: (f32, f32) = (0.55, 0.28);
/// Encoded-sRGB shadow saturation roll-off `(end, strength)` for the Filmic look,
/// keeping deep shadows velvety rather than muddy.
const FILMIC_SHADOW_ROLLOFF: (f32, f32) = (0.22, 0.1);
/// Encoded-sRGB points of the Filmic look's curve: protects deep shadow detail,
/// adds midtone contrast and eases into a gentle highlight shoulder.
const FILMIC_CURVE: &[[f32; 2]] = &[
    [0., 0.],
    [0.08, 0.08],
    [0.22, 0.206],
    [0.5, 0.502],
    [0.76, 0.76],
    [0.9, 0.892],
    [1., 1.],
];

/// Standard and Filmic over `file`, the catalogue profile `entry` read from a file
/// that holds its exact bytes, in that order; neither when the file has a tone curve
/// of its own.
pub fn variations(file: &CameraProfile, entry: &Entry) -> Vec<CameraProfile> {
    let Some(standard) = standard(file) else {
        return Vec::new();
    };
    let mut filmic = standard.clone();
    filmic.name = format!("{} {FILMIC}", file.name);
    filmic.enhanced = Some(filmic_look(file.name.clone(), uuid(FILMIC, entry)));

    if standard.validate().is_err() || filmic.validate().is_err() {
        return Vec::new();
    }
    vec![standard, filmic]
}

fn filmic_look(base_name: String, uuid: String) -> Enhanced {
    Enhanced {
        camera_look: None,
        uuid,
        base_name,
        highlights: 0.,
        shadows: 0.,
        clarity: 0.,
        contrast: 0.,
        blacks: 0.,
        monochrome: false,
        amount: Some(AmountRange {
            table_min: 0.,
            table_max: 2.,
        }),
        table: Some(open::hsv_table(
            FILMIC_BANDS,
            FILMIC_HIGHLIGHT_ROLLOFF,
            FILMIC_SHADOW_ROLLOFF,
        )),
        rgb: None,
        settings: Default::default(),
        channels: None,
        curve: Box::new(CurveLut::new(&ToneCurve {
            points: FILMIC_CURVE.to_vec(),
            ..Default::default()
        })),
    }
}

/// What Download & Apply and Apply use for `file`: its Standard, else the file
/// itself when it already has a tone curve.
pub fn preferred(file: CameraProfile, entry: &Entry) -> CameraProfile {
    variations(&file, entry)
        .into_iter()
        .find(|p| p.name == format!("{} {STANDARD}", file.name))
        .unwrap_or(file)
}

/// The file with the DNG default tone curve: a camera profile, not a look, so it
/// renders exactly as the file would with that curve (a look's table would clip
/// colours above white before Vibrance, which a camera profile's doesn't).
fn standard(file: &CameraProfile) -> Option<CameraProfile> {
    if file.enhanced.is_some() || !is_linear(&file.tone) {
        return None;
    }
    let mut p = file.clone();
    p.name = format!("{} {STANDARD}", file.name);
    p.tone = super::default_tone();
    Some(p)
}

/// Whether every point of a profile tone curve lies on the identity.
fn is_linear(tone: &[[f32; 2]]) -> bool {
    tone.len() >= 2 && tone.iter().all(|[x, y]| (x - y).abs() <= 1e-6)
}

fn uuid(kind: &str, entry: &Entry) -> String {
    use md5::Digest;
    let mut h = md5::Md5::new();
    for part in [UUID_SCHEME, kind, entry.profile.sha256.as_str()] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    h.finalize().iter().map(|b| format!("{b:02X}")).collect()
}

/// `file`, the catalogue profile `entry`'s exact file, and its [`variations`], each
/// with where the Profile menu lists it: in a submenu of its own named after the
/// profile and its source ("NIKON Z F (RawTherapee)"), beside RAWmakase's own groups
/// rather than under one for all community profiles, as Flat, Standard and Filmic
/// there, and elsewhere (the closed menu, Favorites) under a title that names the
/// profile and source too. A file with a curve of its own has no variations and is
/// listed at the top level by that title alone.
pub(super) fn listed(file: &CameraProfile, entry: &Entry) -> Vec<(CameraProfile, MenuEntry)> {
    let named = format!("{} ({})", file.name, entry.source.name);
    let variations = variations(file, entry);
    if variations.is_empty() {
        let top = MenuEntry {
            group: None,
            section: None,
            title: named,
            short: None,
        };
        return vec![(file.clone(), top)];
    }
    let at = |kind: &str| MenuEntry {
        group: Some(named.clone()),
        section: None,
        title: format!("{} {kind} ({})", file.name, entry.source.name),
        short: Some(kind.into()),
    };
    let mut listed = vec![(file.clone(), at(FLAT))];
    for (p, kind) in variations.into_iter().zip([STANDARD, FILMIC]) {
        listed.push((p, at(kind)));
    }
    listed
}

/// Why a profile file under a [`reserved`] name is refused and left unlisted.
pub const RESERVED: &str =
    "its name is a community profile's Standard or Filmic, which RAWmakase builds itself";

/// Whether `name` is a variation's name for some shipped catalogue profile, which
/// no imported profile may take.
pub fn reserved(name: &str) -> bool {
    reserved_in(super::catalogue::catalogue(), name)
}

/// [`reserved`] for the profiles of `catalogue`.
pub(super) fn reserved_in(catalogue: &super::catalogue::Catalogue, name: &str) -> bool {
    catalogue
        .entries()
        .iter()
        .any(|e| variation_names(&e.profile.name).any(|n| n == name))
}

/// The names the variations of a profile named `name` take.
pub(super) fn variation_names(name: &str) -> impl Iterator<Item = String> + '_ {
    [STANDARD, FILMIC]
        .into_iter()
        .map(move |kind| format!("{name} {kind}"))
}
