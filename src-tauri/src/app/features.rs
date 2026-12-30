//! Feature flags: features a release carries switched off, each turned on by its own ID.

use serde::{Deserialize, Serialize};

pub struct Feature {
    /// Stable across versions: a new ID counts as a new flag, whose ID testers enter again.
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

/// The feature flags this release carries; the feature-flags skill explains adding one.
pub const FEATURES: &[Feature] = &[
    Feature {
        id: "data-personas",
        name: "Data personas",
        description: "Expert personas lead the data Mini-Mes' analyses.",
    },
    Feature {
        id: "harness-files",
        name: "Harness files",
        description: "Identity and soul texts before every data Trait's instructions.",
    },
    Feature {
        id: "pdf-librarian",
        name: "PDF Librarian",
        description: "Index PDFs into a per-Project library and search it by meaning.",
    },
];

/// A listed flag as the UI shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FeatureFlag {
    pub id: String,
    pub name: String,
    pub description: String,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredFlag {
    pub id: String,
    pub on: bool,
}

/// The flag whose ID was entered, ignoring spaces around it.
pub fn matching<'a>(features: &'a [Feature], id: &str) -> Option<&'a Feature> {
    let id = id.trim();
    features
        .iter()
        .find(|feature| !id.is_empty() && feature.id == id)
}

/// The listed flags, in list order, each with its switch. In Mini-Me a flag is listed once its ID
/// was entered (`stored`); in Mini-Me Canary every flag is, off until switched on. Stored IDs of
/// flags not in `features` are ignored.
pub fn listed(features: &[Feature], stored: &[StoredFlag], is_canary: bool) -> Vec<FeatureFlag> {
    features
        .iter()
        .filter_map(|feature| {
            let switch = stored.iter().find(|flag| flag.id == feature.id);
            if switch.is_none() && !is_canary {
                return None;
            }
            Some(FeatureFlag {
                id: feature.id.to_string(),
                name: feature.name.to_string(),
                description: feature.description.to_string(),
                on: switch.is_some_and(|flag| flag.on),
            })
        })
        .collect()
}
