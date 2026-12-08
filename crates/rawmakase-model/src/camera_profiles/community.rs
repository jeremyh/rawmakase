//! Standard and Color for a community camera profile from the catalogue
//! ([`super::catalogue`]), beside the downloaded file itself, which the Profile menu
//! lists as Flat (docs/lightroom-profiles.md#community-camera-profiles).
//!
//! RawTherapee's and ART's profiles measure colour and leave contrast to a later
//! step of their own, so their tone curve is a straight line and they look flat and
//! dark on their own. For such a file, Standard is the same profile with the DNG
//! default tone curve, the one RAWmakase Standard and Adobe Standard have, and Color
//! is RAWmakase Color's look over that Standard. The curve replaces the file's in the
//! profile itself rather than coming as a look's curve: a look's curve applies after
//! the profile's tone, channel by channel, and would render differently.
//!
//! Both are built only for a library file that holds a catalogue profile's exact
//! bytes, so a name always means the same rendering. Standard is a camera profile
//! that XMP, presets and raw defaults name ("NIKON Z F Standard"), as they name
//! RAWmakase Standard; Color is a look over it with a UUID made from the pinned
//! SHA-256 of the file, so a preset or sidecar that names it finds it again. No
//! imported profile may take either name ([`reserved`]).
use super::{CameraProfile, catalogue::Entry, library::MenuEntry, open};

/// The menu titles of the downloaded file and the two built over it.
pub const FLAT: &str = "Flat";
pub const STANDARD: &str = "Standard";
pub const COLOR: &str = "Color";

/// Identifies a variation's UUID scheme; changing it gives every variation a new
/// UUID, so presets naming the old ones no longer find them.
const UUID_SCHEME: &str = "rawmakase-community-look-v1";

/// Standard and Color over `file`, the catalogue profile `entry` read from a file
/// that holds its exact bytes, in that order; neither when the file has a tone curve
/// of its own.
pub fn variations(file: &CameraProfile, entry: &Entry) -> Vec<CameraProfile> {
    let Some(standard) = standard(file) else {
        return Vec::new();
    };
    let mut color = standard.clone();
    color.name = format!("{} {COLOR}", file.name);
    let mut look = open::color_look(file.name.clone());
    look.uuid = uuid(COLOR, entry);
    color.enhanced = Some(look);
    if standard.validate().is_err() || color.validate().is_err() {
        return Vec::new();
    }
    vec![standard, color]
}

/// What Download & Apply and Apply use for `file`: its Color, as new photos take
/// RAWmakase Color, else the file itself.
pub fn preferred(file: CameraProfile, entry: &Entry) -> CameraProfile {
    variations(&file, entry)
        .into_iter()
        .find(|p| p.name == format!("{} {COLOR}", file.name))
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
/// rather than under one for all community profiles, as Flat, Standard and Color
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
    for (p, kind) in variations.into_iter().zip([STANDARD, COLOR]) {
        listed.push((p, at(kind)));
    }
    listed
}

/// Why a profile file under a [`reserved`] name is refused and left unlisted.
pub const RESERVED: &str =
    "its name is a community profile's Standard or Color, which RAWmakase builds itself";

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
    [STANDARD, COLOR]
        .into_iter()
        .map(move |kind| format!("{name} {kind}"))
}
