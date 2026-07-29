# starwars-graphql

FastFusion foundation-libraries learning series · **Phase 1: async-graphql + axum**

A GraphQL server built from scratch around the classic Star Wars schema. Dependency
versions are deliberately aligned with FastFusion (railgun):
async-graphql **7.2.1** · axum **0.8.x** · tokio 1.x · edition 2024.

## Quick start

```bash
cargo run
# Open http://127.0.0.1:8000 in a browser → GraphiQL UI
# (browse the schema in the Docs panel on the left)
```

From the command line:

```bash
curl -s -X POST http://127.0.0.1:8000/graphql \
  -H 'content-type: application/json' \
  -d '{"query":"{ hero(episode: EMPIRE) { name } }"}'
```

Run the tests: `cargo test` (store unit tests + `schema.execute()` integration
tests, no HTTP involved).

## Schema

```graphql
enum Episode { NEW_HOPE, EMPIRE, JEDI }

interface Character {
  id: ID!
  name: String!
  friends: [Character!]!
  appearsIn: [Episode!]!
}

type Human implements Character { homePlanet: String, ... }
type Droid implements Character { primaryFunction: String, ... }

type Query {
  hero(episode: Episode): Character!   # EMPIRE → Luke, otherwise → R2-D2
  human(id: ID!): Human
  droid(id: ID!): Droid
  characters: [Character!]!
}
```

## Example queries, easy to advanced (run them one by one in GraphiQL)

**1. Basic fields**

```graphql
{ hero { name } }
```

**2. Nested association (friends are joined by the resolver via foreign keys)**

```graphql
{ hero(episode: EMPIRE) { name friends { name appearsIn } } }
```

**3. Interface + inline fragments (implementor-specific fields)**

```graphql
{
  hero {
    __typename
    name
    ... on Human { homePlanet }
    ... on Droid { primaryFunction }
  }
}
```

**4. Variables and operation names**

```graphql
query HumanById($id: ID!) {
  human(id: $id) { name homePlanet }
}
# variables: { "id": "1003" }
```

**5. Aliases + multiple root fields in one query**

```graphql
{
  empireHero: hero(episode: EMPIRE) { name }
  jediHero: hero(episode: JEDI) { name }
  all: characters { id name }
}
```

## Concept mapping to FastFusion

| This project | async-graphql mechanism | FastFusion counterpart |
|---|---|---|
| `Character` interface | `#[derive(Interface)]` enum (variants = implementors) | UDM interface model → implementors (InterfaceModel) |
| Each async fn in `#[Object]` | field resolver | fusion-graphql resolvers/model/* |
| `friends` looked up by friend_ids | association (edge) resolution | edge resolvers (model_edge_list etc.) |
| `ctx.data_unchecked::<Store>()` | schema-global data | FFSessionContext / session data |
| `build_schema()` | `Schema::build(...)` | fusion-schema (built dynamically via dynamic-schema) |
| GraphiQL (GET /) | `GraphiQLSource` | fusion-lite's `enable_graphiql` |
| data/*.json (two "tables") | loaded via serde at startup | snapshot parquet (replaced in Phase 2) |
| `resolve_friends` per-item lookups | textbook N+1 | optimized with DataLoader in Phase 4 |

## Roadmap

- [x] **Phase 1**: axum + async-graphql, JSON file storage (this phase)
- [ ] **Phase 2**: swap the data layer to parquet, read via the arrow/parquet crates
      (schema untouched, only `store.rs` changes)
- [ ] **Phase 3**: introduce DataFusion — register parquet as tables, resolvers build
      query plans, push arguments down as WHERE clauses (mirrors FastFusion's
      resolver → LogicalPlan pipeline)
- [ ] **Phase 4** (optional): rebuild the same schema with `dynamic-schema`
      (what fusion-schema does), fix N+1 with DataLoader, mutations/subscriptions

## Project layout

```
src/
├── main.rs    # tokio entry + axum routes + GraphiQL
├── model.rs   # storage-layer records (serde; storage schema ≠ API schema)
├── store.rs   # JSON loading → HashMap indexes + lookup methods
│              # (Phase 2 swaps this file to parquet — nothing else changes)
└── schema.rs  # GraphQL types + resolvers (the main thing to study)
data/
├── humans.json   # "table" 1
└── droids.json   # "table" 2
```
