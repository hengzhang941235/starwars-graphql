//! Storage-layer data records (one-to-one with the JSON files).
//!
//! Layering convention: this file only cares about "what the data looks like"
//! (serde deserialization). How the data is exposed over GraphQL is the job of
//! `schema.rs` — mirroring FastFusion's separation of "storage schema
//! (snapshot/parquet) ≠ API schema (GraphQL)".

use async_graphql::Enum;
use serde::Deserialize;

/// Star Wars trilogy episodes.
///
/// One type carries two derives at once:
/// - `Deserialize`: read from the JSON data files (strings like "NEW_HOPE")
/// - `async_graphql::Enum`: exposed directly as a GraphQL enum
///   (async-graphql renames variants to SCREAMING_SNAKE_CASE automatically,
///   matching GraphQL conventions)
#[derive(Enum, Deserialize, Copy, Clone, Eq, PartialEq, Debug)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Episode {
    /// Episode IV: A New Hope
    NewHope,
    /// Episode V: The Empire Strikes Back
    Empire,
    /// Episode VI: Return of the Jedi
    Jedi,
}

/// One row in data/humans.json.
#[derive(Deserialize, Clone, Debug)]
pub struct HumanRecord {
    pub id: String,
    pub name: String,
    /// Friends are stored as IDs only (foreign keys); the join happens in the
    /// GraphQL resolver.
    #[serde(default)]
    pub friend_ids: Vec<String>,
    #[serde(default)]
    pub appears_in: Vec<Episode>,
    pub home_planet: Option<String>,
}

/// One row in data/droids.json.
#[derive(Deserialize, Clone, Debug)]
pub struct DroidRecord {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub friend_ids: Vec<String>,
    #[serde(default)]
    pub appears_in: Vec<Episode>,
    pub primary_function: Option<String>,
}

/// Unified view across the two "tables" — the return type of
/// `Store::character` / `all_characters`. `schema.rs` converts it into the
/// GraphQL `Character` interface.
#[derive(Clone, Debug)]
pub enum CharacterRecord {
    Human(HumanRecord),
    Droid(DroidRecord),
}

impl CharacterRecord {
    pub fn id(&self) -> &str {
        match self {
            CharacterRecord::Human(h) => &h.id,
            CharacterRecord::Droid(d) => &d.id,
        }
    }
}
