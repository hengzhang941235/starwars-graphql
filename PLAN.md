# Learning project: starwars-graphql — intro to async-graphql + axum (FastFusion foundation-libraries series · Phase 1)

> This is the complete implementation plan for Phase 1 (approved and implemented on
> 2026-07-28, baseline commit `5c26ef3`). Kept in the repo for repeated study; the
> plans for Phase 2/3/4 will be added as separate documents.

## Context (why this project exists)

The author works on FastFusion (plasma/fusion-lite) on a data-serving team and wants
to systematically learn the three foundation libraries it depends on:
**async-graphql, DataFusion, and Arrow**. This project builds a GraphQL server from
scratch around the classic **Star Wars schema**, evolving in phases:

- **Phase 1 (implemented here)**: axum + async-graphql, data in local JSON files —
  digest the core concepts of the GraphQL execution engine first
- Phase 2 (later): swap the data layer to parquet via the arrow/parquet crates —
  schema untouched, storage only
- Phase 3 (later): introduce DataFusion; resolvers produce query plans — mirroring
  FastFusion's resolver → LogicalPlan pipeline
- Phase 4 (optional): rebuild the same schema with `dynamic-schema` (exactly what
  FastFusion's fusion-schema does), fix N+1 with DataLoader

**Versions deliberately aligned with FastFusion** (taken from railgun/Cargo.toml),
so everything learned transfers directly to work:

| Library | This project | FastFusion actual |
|---|---|---|
| async-graphql | 7.2 (upstream) | 7.2.1 (fork) |
| async-graphql-axum | 7.2 | 7.2.1 |
| axum | 0.8 | 0.8.6 |
| tokio | 1.x (full) | 1.29+ (full) |
| edition | 2024 | 2024 |

## Location and layout

`~/Develop/Study/Rust/starwars-graphql/` (new cargo binary project, git-managed,
one commit per phase)

```
starwars-graphql/
├── Cargo.toml
├── README.md            # quick start + example queries + FastFusion concept mapping
├── data/
│   ├── humans.json      # human seed data (≈5 rows)
│   └── droids.json      # droid seed data (≈2 rows)
└── src/
    ├── main.rs          # tokio entry + axum routes + GraphiQL
    ├── model.rs         # storage-layer record structs (serde Deserialize)
    ├── store.rs         # JSON loading → in-memory HashMap indexes + lookups
    └── schema.rs        # GraphQL types + QueryRoot resolvers
```

> Two JSON files = the mental model of two "tables"; when Phase 2 switches to
> parquet they map one-to-one (humans.parquet / droids.parquet).

## GraphQL schema (the classic Star Wars example from the GraphQL spec)

```graphql
enum Episode { NEW_HOPE, EMPIRE, JEDI }

interface Character {
  id: ID!
  name: String!
  friends: [Character!]!
  appearsIn: [Episode!]!
}

type Human implements Character { ... homePlanet: String }
type Droid implements Character { ... primaryFunction: String }

type Query {
  hero(episode: Episode): Character!   # EMPIRE → Luke, otherwise → R2-D2
  human(id: ID!): Human
  droid(id: ID!): Droid
  characters: [Character!]!            # list everything, handy for GraphiQL browsing
}
```

**Core learning points (and the FastFusion mapping)**:

| Concept here | async-graphql mechanism | FastFusion counterpart |
|---|---|---|
| Character interface | `#[derive(Interface)]` enum (Rust models GraphQL interfaces as enums) | UDM interface model → implementors (InterfaceModel) |
| Scalar fields | `#[derive(SimpleObject)]` + `#[graphql(complex)]` | fields registered dynamically by fusion-schema |
| friends association | hand-written async resolver in `#[ComplexObject]`, looks up Store from ctx by friend_ids | fusion-graphql edge resolvers (model_edge_list etc.) |
| `ctx.data::<Store>()` | schema-global data injection | FFSessionContext / session data |
| GraphiQL | `async_graphql::http::GraphiQLSource` | fusion-lite's enable_graphiql |
| JSON file storage | loaded via serde_json at startup | snapshot parquet (replaced in Phase 2) |

## Implementation notes

**Dependencies (Cargo.toml)**: `async-graphql = "7.2"`, `async-graphql-axum = "7.2"`,
`axum = "0.8"`, `tokio = { version = "1", features = ["full"] }`, `serde` (derive),
`serde_json`, `anyhow` (startup errors only — keeping the learning project simple;
note that railgun forbids anyhow, but that's a work-repo convention), `tracing` +
`tracing-subscriber` (FastFusion uses tracing heavily; build the habit early).

**model.rs**: `HumanRecord` / `DroidRecord` (with `id`, `name`,
`friend_ids: Vec<String>`, `appears_in: Vec<Episode>`, plus type-specific fields),
serde deserialization.

**store.rs**: `Store::load(data_dir) -> anyhow::Result<Store>` reads the two JSON
files into `HashMap<String, Record>`; methods: `human(id)`, `droid(id)`,
`character(id)` (across both tables), `hero(episode)` (EMPIRE → "1000" Luke,
otherwise → "2001" R2-D2, per the spec convention), `all_characters()`. Includes
unit tests for loading/lookups.

**schema.rs**: `Episode` (`#[derive(Enum)]`), `Human`/`Droid` (SimpleObject +
complex, friends resolver hand-written), `Character` (`#[derive(Interface)]`
declaring the shared fields), `QueryRoot` (`#[Object]`),
`build_schema(store) -> Schema<QueryRoot, EmptyMutation, EmptySubscription>`.
Includes `schema.execute()` integration tests: hero query + interface inline
fragment (`... on Human`) asserting the returned JSON.

**main.rs**: tracing init → `Store::load("data")` → `build_schema` → axum routes:
`GET /` returns the GraphiQL page, `POST /graphql` goes through the
`async_graphql_axum::GraphQL` service → listen on `127.0.0.1:8000`.

**Seed data**: the spec's classic seven characters — Luke (1000), Vader (1001),
Han (1002), Leia (1003), Tarkin (1004), C-3PO (2000), R2-D2 (2001), with the
official friends links and appearsIn.

**README.md**: quick start (`cargo run` → open http://localhost:8000), 4-5 example
queries from basic to advanced (basic fields → nested friends → inline fragments →
variables), the FastFusion concept-mapping table above, and the Phase 2-4 roadmap.

## Implementation steps

1. `cargo new starwars-graphql` under `~/Develop/Study/Rust` (git init included)
2. Write Cargo.toml dependencies (versions above, edition 2024)
3. Write data/humans.json and data/droids.json seed data
4. Implement model.rs + store.rs (with store unit tests)
5. Implement schema.rs (with schema.execute integration tests)
6. Implement main.rs (axum + GraphiQL assembly)
7. `cargo fmt` + `cargo clippy` + `cargo test` all green
8. Write README.md
9. git commit (Phase 1 baseline)

## Verification

1. `cargo test` — store loading/lookup + schema execution tests pass
2. `cargo run` → server listens on port 8000
3. `curl -X POST http://localhost:8000/graphql -H 'content-type: application/json' -d '{"query":"{ hero(episode: EMPIRE) { name friends { name } } }"}'` → returns Luke + friends
4. Open http://localhost:8000 in a browser → GraphiQL works interactively; run all
   README examples (including the `... on Human` inline fragment to verify
   interface dispatch)

---

## Post-implementation notes (deviations from the plan — worth studying)

The implementation matches the plan almost exactly, with one deliberate deviation:

- **Human/Droid do not use the `SimpleObject + ComplexObject` hybrid; every field
  is a hand-written `#[Object]` resolver instead.**
  Reason: `#[derive(Interface)]` requires each implementor's resolver to match the
  interface field declaration **exactly** (name and type). Hand-written `#[Object]`
  impls (one async fn per field) give precise control over return types
  (`ID`/`&str`/`&[Episode]`), matching the official async-graphql Star Wars example.
  As a bonus, it demonstrates "every field is a resolver" more clearly.
  The `SimpleObject` style suits plain objects without interface constraints —
  both styles are worth knowing.

Verified results: 6 tests green; the resolved versions were async-graphql 7.2.1 /
axum 0.8.9 (same as FastFusion).
