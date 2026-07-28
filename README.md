# starwars-graphql

FastFusion 基础库学习系列 · **Phase 1:async-graphql + axum**

用最经典的星球大战 schema 从零搭一个 GraphQL server。依赖版本刻意对齐 FastFusion(railgun):
async-graphql **7.2.1** · axum **0.8.x** · tokio 1.x · edition 2024。

## 快速开始

```bash
cargo run
# 浏览器打开 http://127.0.0.1:8000  →  GraphiQL 交互界面(左侧 Docs 面板可浏览 schema)
```

命令行方式:

```bash
curl -s -X POST http://127.0.0.1:8000/graphql \
  -H 'content-type: application/json' \
  -d '{"query":"{ hero(episode: EMPIRE) { name } }"}'
```

跑测试:`cargo test`(store 单元测试 + `schema.execute()` 集成测试,不经过 HTTP)。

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
  hero(episode: Episode): Character!   # EMPIRE → Luke,其它 → R2-D2
  human(id: ID!): Human
  droid(id: ID!): Droid
  characters: [Character!]!
}
```

## 由浅入深的示例查询(在 GraphiQL 里逐个跑)

**1. 基础字段**

```graphql
{ hero { name } }
```

**2. 嵌套关联(friends 是 resolver 按外键查出来的)**

```graphql
{ hero(episode: EMPIRE) { name friends { name appearsIn } } }
```

**3. interface + 内联片段(按具体类型取专属字段)**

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

**4. 变量与操作名**

```graphql
query HumanById($id: ID!) {
  human(id: $id) { name homePlanet }
}
# variables: { "id": "1003" }
```

**5. 别名 + 一次查多个**

```graphql
{
  empireHero: hero(episode: EMPIRE) { name }
  jediHero: hero(episode: JEDI) { name }
  all: characters { id name }
}
```

## 与 FastFusion 的概念对照

| 本项目 | async-graphql 机制 | FastFusion 对应物 |
|---|---|---|
| `Character` interface | `#[derive(Interface)]` 枚举(变体 = 实现者) | UDM interface model → implementors(InterfaceModel) |
| `#[Object]` 里的每个 async fn | 字段 resolver | fusion-graphql resolvers/model/* |
| `friends` 按 friend_ids 查 Store | 关联(edge)解析 | edge resolver(model_edge_list 等) |
| `ctx.data_unchecked::<Store>()` | Schema 全局数据 | FFSessionContext / session 数据 |
| `build_schema()` | `Schema::build(...)` | fusion-schema(用 dynamic-schema 动态建) |
| GraphiQL(GET /) | `GraphiQLSource` | fusion-lite 的 `enable_graphiql` |
| data/*.json(两张"表") | serde 启动加载 | snapshot parquet(Phase 2 替换) |
| `resolve_friends` 逐个查 | 教科书式 N+1 | Phase 4 用 DataLoader 优化 |

## 路线图

- [x] **Phase 1**:axum + async-graphql,JSON 文件存储(本阶段)
- [ ] **Phase 2**:数据层换 parquet,用 arrow/parquet crate 读取(schema 不变,只换 `store.rs`)
- [ ] **Phase 3**:引入 DataFusion —— 注册 parquet 为表,resolver 生成查询计划,参数下推为 WHERE(镜像 FastFusion 的 resolver → LogicalPlan 流水线)
- [ ] **Phase 4**(可选):`dynamic-schema` 重建同一 schema(即 fusion-schema 的做法)、DataLoader 解决 N+1、mutation/subscription

## 项目结构

```
src/
├── main.rs    # tokio 入口 + axum 路由 + GraphiQL
├── model.rs   # 存储层记录(serde;存储 schema ≠ API schema 的分层)
├── store.rs   # JSON 加载 → HashMap 索引 + 查询方法(Phase 2 换 parquet 只动这里)
└── schema.rs  # GraphQL 类型 + resolver(学习重点)
data/
├── humans.json   # "表" 1
└── droids.json   # "表" 2
```
