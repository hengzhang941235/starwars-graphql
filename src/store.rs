//! In-memory data store: loaded from JSON files at startup, indexed by HashMap.
//!
//! - Phase 2 plan: swap JSON for parquet (arrow/parquet crates) while keeping
//!   this module's public method signatures unchanged.
//! - FastFusion counterpart: a minimal version of the "per-session data
//!   context" — resolvers grab it via `ctx.data::<Store>()`, just like
//!   fusion-graphql pulls data from FFSessionContext.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context as _, Result};

use crate::model::{CharacterRecord, DroidRecord, Episode, HumanRecord};

pub struct Store {
    humans: HashMap<String, HumanRecord>,
    droids: HashMap<String, DroidRecord>,
}

impl Store {
    /// Read humans.json / droids.json from `data_dir`.
    pub fn load(data_dir: impl AsRef<Path>) -> Result<Self> {
        let dir = data_dir.as_ref();
        let humans: Vec<HumanRecord> = read_json(&dir.join("humans.json"))?;
        let droids: Vec<DroidRecord> = read_json(&dir.join("droids.json"))?;
        Ok(Self {
            humans: humans.into_iter().map(|h| (h.id.clone(), h)).collect(),
            droids: droids.into_iter().map(|d| (d.id.clone(), d)).collect(),
        })
    }

    pub fn human(&self, id: &str) -> Option<&HumanRecord> {
        self.humans.get(id)
    }

    pub fn droid(&self, id: &str) -> Option<&DroidRecord> {
        self.droids.get(id)
    }

    /// Look up by ID across both "tables" — used by friends resolution.
    pub fn character(&self, id: &str) -> Option<CharacterRecord> {
        self.humans
            .get(id)
            .cloned()
            .map(CharacterRecord::Human)
            .or_else(|| self.droids.get(id).cloned().map(CharacterRecord::Droid))
    }

    /// Classic GraphQL-spec convention: the hero of EMPIRE is Luke (1000),
    /// otherwise R2-D2 (2001).
    pub fn hero(&self, episode: Option<Episode>) -> CharacterRecord {
        match episode {
            Some(Episode::Empire) => self.character("1000"),
            _ => self.character("2001"),
        }
        .expect("seed data must contain 1000 (Luke) and 2001 (R2-D2)")
    }

    /// All characters, sorted by ID for stable output.
    pub fn all_characters(&self) -> Vec<CharacterRecord> {
        let mut all: Vec<CharacterRecord> = self
            .humans
            .values()
            .cloned()
            .map(CharacterRecord::Human)
            .chain(self.droids.values().cloned().map(CharacterRecord::Droid))
            .collect();
        all.sort_by(|a, b| a.id().cmp(b.id()));
        all
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("failed to parse {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::load(concat!(env!("CARGO_MANIFEST_DIR"), "/data")).expect("load seed data")
    }

    #[test]
    fn loads_seed_data() {
        let s = store();
        assert_eq!(s.human("1000").unwrap().name, "Luke Skywalker");
        assert_eq!(s.droid("2001").unwrap().name, "R2-D2");
        assert_eq!(s.all_characters().len(), 7);
    }

    #[test]
    fn hero_follows_spec_convention() {
        let s = store();
        assert_eq!(s.hero(Some(Episode::Empire)).id(), "1000"); // Luke
        assert_eq!(s.hero(None).id(), "2001"); // R2-D2
        assert_eq!(s.hero(Some(Episode::Jedi)).id(), "2001");
    }

    #[test]
    fn character_looks_up_across_tables() {
        let s = store();
        assert!(matches!(
            s.character("1002"),
            Some(CharacterRecord::Human(_))
        ));
        assert!(matches!(
            s.character("2000"),
            Some(CharacterRecord::Droid(_))
        ));
        assert!(s.character("9999").is_none());
    }
}
