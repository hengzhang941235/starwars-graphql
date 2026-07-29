//! GraphQL layer: type definitions + resolvers.
//!
//! Key learning points (with their FastFusion counterparts):
//! - **Every field is a resolver**: each async fn inside a `#[Object]` impl
//!   corresponds to one field in the schema. (fusion-graphql's
//!   resolvers/model/* do exactly this, except the fields come from UDM models
//!   and are generated dynamically.)
//! - **Interfaces are modeled as enums**: the GraphQL `Character` interface is
//!   an enum on the Rust side, each variant being an object type that
//!   implements the interface — isomorphic to UDM's interface model →
//!   implementors.
//! - **Associations (friends) are resolved inside resolvers**: the storage
//!   layer only has friend_ids (foreign keys); the resolver pulls the Store
//!   out of `ctx` and looks them up — the counterpart of fusion-graphql's edge
//!   resolvers.
//! - Doc comments (///) become GraphQL descriptions, visible in GraphiQL's
//!   Docs panel.

use async_graphql::{Context, EmptyMutation, EmptySubscription, ID, Interface, Object, Schema};

use crate::model::{CharacterRecord, DroidRecord, Episode, HumanRecord};
use crate::store::Store;

pub type StarWarsSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;

/// Build the Schema and inject the Store as global data (resolvers fetch it
/// with `ctx.data_unchecked::<Store>()`).
/// FastFusion counterpart: the Schema is built in fusion-schema, and session
/// data hangs off FFSessionContext.
pub fn build_schema(store: Store) -> StarWarsSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription)
        .data(store)
        .finish()
}

/// A human character (implements the Character interface).
///
/// Newtype wrapping the storage record: the GraphQL object owns the data;
/// which fields get exposed is decided by the `#[Object]` impl below.
pub struct Human(HumanRecord);

#[Object]
impl Human {
    /// Unique ID of the character
    async fn id(&self) -> ID {
        ID(self.0.id.clone())
    }

    /// Name of the character
    async fn name(&self) -> &str {
        &self.0.name
    }

    /// Friends of this character (across Human/Droid)
    async fn friends(&self, ctx: &Context<'_>) -> Vec<Character> {
        resolve_friends(ctx.data_unchecked::<Store>(), &self.0.friend_ids)
    }

    /// Episodes this character appears in
    async fn appears_in(&self) -> &[Episode] {
        &self.0.appears_in
    }

    /// Home planet (Human-specific field)
    async fn home_planet(&self) -> Option<&str> {
        self.0.home_planet.as_deref()
    }
}

/// A droid character (implements the Character interface).
pub struct Droid(DroidRecord);

#[Object]
impl Droid {
    /// Unique ID of the character
    async fn id(&self) -> ID {
        ID(self.0.id.clone())
    }

    /// Name of the character
    async fn name(&self) -> &str {
        &self.0.name
    }

    /// Friends of this character (across Human/Droid)
    async fn friends(&self, ctx: &Context<'_>) -> Vec<Character> {
        resolve_friends(ctx.data_unchecked::<Store>(), &self.0.friend_ids)
    }

    /// Episodes this character appears in
    async fn appears_in(&self) -> &[Episode] {
        &self.0.appears_in
    }

    /// Primary function (Droid-specific field)
    async fn primary_function(&self) -> Option<&str> {
        self.0.primary_function.as_deref()
    }
}

/// GraphQL interface: `interface Character { id name friends appearsIn }`.
///
/// async-graphql models interfaces as enums: variants = implementors;
/// `field(...)` declares the shared fields and requires every variant type to
/// have a resolver with an **exactly matching signature**.
/// Queries can use inline fragments (`... on Human`) to access
/// implementor-specific fields.
#[derive(Interface)]
#[graphql(
    field(name = "id", ty = "ID", desc = "Unique ID of the character"),
    field(name = "name", ty = "&str", desc = "Name of the character"),
    field(
        name = "friends",
        ty = "Vec<Character>",
        desc = "Friends of this character"
    ),
    field(
        name = "appears_in",
        ty = "&[Episode]",
        desc = "Episodes this character appears in"
    )
)]
pub enum Character {
    Human(Human),
    Droid(Droid),
}

impl From<CharacterRecord> for Character {
    fn from(rec: CharacterRecord) -> Self {
        match rec {
            CharacterRecord::Human(h) => Character::Human(Human(h)),
            CharacterRecord::Droid(d) => Character::Droid(Droid(d)),
        }
    }
}

/// Association resolution: look up the Store by foreign key.
/// Note that each friend is looked up individually — the textbook N+1 shape.
/// Phase 4 will optimize this with async-graphql's DataLoader.
fn resolve_friends(store: &Store, ids: &[String]) -> Vec<Character> {
    ids.iter()
        .filter_map(|id| store.character(id))
        .map(Character::from)
        .collect()
}

/// Query root: every field of `type Query` is defined here.
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    /// The hero of an episode: EMPIRE → Luke, omitted or anything else → R2-D2
    /// (the GraphQL spec example's convention)
    async fn hero(
        &self,
        ctx: &Context<'_>,
        #[graphql(desc = "When omitted, returns R2-D2, the hero of the saga")] episode: Option<
            Episode,
        >,
    ) -> Character {
        ctx.data_unchecked::<Store>().hero(episode).into()
    }

    /// Look up a human by ID
    async fn human(&self, ctx: &Context<'_>, id: ID) -> Option<Human> {
        ctx.data_unchecked::<Store>()
            .human(id.as_str())
            .cloned()
            .map(Human)
    }

    /// Look up a droid by ID
    async fn droid(&self, ctx: &Context<'_>, id: ID) -> Option<Droid> {
        ctx.data_unchecked::<Store>()
            .droid(id.as_str())
            .cloned()
            .map(Droid)
    }

    /// All characters (sorted by ID)
    async fn characters(&self, ctx: &Context<'_>) -> Vec<Character> {
        ctx.data_unchecked::<Store>()
            .all_characters()
            .into_iter()
            .map(Character::from)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> StarWarsSchema {
        let store =
            Store::load(concat!(env!("CARGO_MANIFEST_DIR"), "/data")).expect("load seed data");
        build_schema(store)
    }

    /// hero query + inline fragment: verifies interface dispatch by concrete type
    #[tokio::test]
    async fn hero_query_resolves_interface() {
        let resp = schema()
            .execute(r#"{ hero(episode: EMPIRE) { id name ... on Human { homePlanet } } }"#)
            .await;
        assert!(resp.errors.is_empty(), "{:?}", resp.errors);
        assert_eq!(
            resp.data.into_json().unwrap(),
            json!({
                "hero": {
                    "id": "1000",
                    "name": "Luke Skywalker",
                    "homePlanet": "Tatooine"
                }
            })
        );
    }

    /// friends association: verifies the resolver joins foreign keys via the Store
    #[tokio::test]
    async fn friends_are_resolved_from_store() {
        let resp = schema()
            .execute(r#"{ hero { name friends { name } } }"#)
            .await;
        assert!(resp.errors.is_empty(), "{:?}", resp.errors);
        let data = resp.data.into_json().unwrap();
        assert_eq!(data["hero"]["name"], "R2-D2");
        let names: Vec<&str> = data["hero"]["friends"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["Luke Skywalker", "Han Solo", "Leia Organa"]);
    }

    /// Nullable fields and missing IDs
    #[tokio::test]
    async fn lookup_by_id_handles_missing() {
        let resp = schema()
            .execute(r#"{ human(id: "9999") { name } droid(id: "2000") { name primaryFunction } }"#)
            .await;
        assert!(resp.errors.is_empty(), "{:?}", resp.errors);
        assert_eq!(
            resp.data.into_json().unwrap(),
            json!({
                "human": null,
                "droid": { "name": "C-3PO", "primaryFunction": "Protocol" }
            })
        );
    }
}
