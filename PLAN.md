# 学习项目:starwars-graphql —— async-graphql + axum 入门(FastFusion 基础库系列 · Phase 1)

> 本文是 Phase 1 的完整实施计划(2026-07-28 批准并已实现,基线提交 `5c26ef3`)。
> 保留在仓库里供反复学习:后续 Phase 2/3/4 的计划也将追加为独立文档。

## Context(为什么做这个)

你在 data serving 组开发 FastFusion(plasma/fusion-lite),想系统学习它依赖的三大基础库:**async-graphql、DataFusion、Arrow**。本项目用最经典的**星球大战 schema** 从零搭一个 GraphQL server,分阶段演进:

- **Phase 1(本次实现)**:axum + async-graphql,数据存本地 JSON 文件 —— 先把 GraphQL 执行引擎的核心概念吃透
- Phase 2(以后):数据层换 parquet,用 arrow/parquet crate 读取 —— schema 不动,只换存储
- Phase 3(以后):引入 DataFusion,resolver 生成查询计划 —— 镜像 FastFusion 的 resolver → LogicalPlan 流水线
- Phase 4(可选):用 `dynamic-schema` 重建同一 schema(FastFusion 的 fusion-schema 正是用它动态建 schema)、DataLoader 解决 N+1

**版本刻意对齐 FastFusion**(查自 railgun/Cargo.toml),学到的直接能用在工作上:

| 库 | 学习项目 | FastFusion 实际 |
|---|---|---|
| async-graphql | 7.2(上游) | 7.2.1(fork) |
| async-graphql-axum | 7.2 | 7.2.1 |
| axum | 0.8 | 0.8.6 |
| tokio | 1.x (full) | 1.29+ (full) |
| edition | 2024 | 2024 |

## 项目位置与结构

`~/Develop/Study/Rust/starwars-graphql/`(新建 cargo 二进制项目,git 管理,每个 Phase 一个提交)

```
starwars-graphql/
├── Cargo.toml
├── README.md            # 快速开始 + 示例查询 + FastFusion 概念对照表
├── data/
│   ├── humans.json      # 人类角色种子数据(≈5 条)
│   └── droids.json      # 机器人种子数据(≈2 条)
└── src/
    ├── main.rs          # tokio 入口 + axum 路由 + GraphiQL
    ├── model.rs         # 存储层记录结构(serde Deserialize)
    ├── store.rs         # JSON 加载 → 内存 HashMap 索引 + 查询方法
    └── schema.rs        # GraphQL 类型 + QueryRoot resolver
```

> 两个 JSON 文件 = 两张"表"的心智模型,Phase 2 换 parquet 时一一对应(humans.parquet / droids.parquet)。

## GraphQL Schema(GraphQL 官方规范的经典星战示例)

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
  hero(episode: Episode): Character!   # EMPIRE → Luke,其它 → R2-D2
  human(id: ID!): Human
  droid(id: ID!): Droid
  characters: [Character!]!            # 列出全部,便于在 GraphiQL 里浏览
}
```

**核心学习点(也是与 FastFusion 的对照)**:

| 本项目概念 | async-graphql 机制 | FastFusion 对应物 |
|---|---|---|
| Character 接口 | `#[derive(Interface)]` 枚举(Rust 用 enum 建模 GraphQL interface) | UDM 的 interface model → implementors(InterfaceModel) |
| 标量字段 | `#[derive(SimpleObject)]` + `#[graphql(complex)]` | fusion-schema 动态注册的字段 |
| friends 关联解析 | `#[ComplexObject]` 手写 async resolver,从 ctx 取 Store 按 friend_ids 查 | fusion-graphql 的 edge resolver(model_edge_list 等) |
| `ctx.data::<Store>()` | Schema 全局数据注入 | FFSessionContext / session 数据 |
| GraphiQL | `async_graphql::http::GraphiQLSource` | fusion-lite 的 enable_graphiql |
| JSON 文件存储 | serde_json 启动时加载 | snapshot parquet(Phase 2 替换) |

## 实现要点

**依赖(Cargo.toml)**:`async-graphql = "7.2"`、`async-graphql-axum = "7.2"`、`axum = "0.8"`、`tokio = { version = "1", features = ["full"] }`、`serde`(derive)、`serde_json`、`anyhow`(仅启动期错误,学习项目从简;注意 railgun 里禁 anyhow,那是工作仓库约定)、`tracing` + `tracing-subscriber`(FastFusion 重度使用 tracing,顺带养成习惯)。

**model.rs**:`HumanRecord` / `DroidRecord`(含 `id`、`name`、`friend_ids: Vec<String>`、`appears_in: Vec<Episode>`、各自专属字段),serde 反序列化。

**store.rs**:`Store::load(data_dir) -> anyhow::Result<Store>` 读两个 JSON 建 `HashMap<String, Record>`;方法:`human(id)`、`droid(id)`、`character(id)`(跨两表)、`hero(episode)`(EMPIRE→"1000" Luke,否则→"2001" R2-D2,规范约定)、`all_characters()`。含加载/查询的单元测试。

**schema.rs**:`Episode`(`#[derive(Enum)]`)、`Human`/`Droid`(SimpleObject + complex,friends 手写 resolver)、`Character`(`#[derive(Interface)]`,声明公共字段)、`QueryRoot`(`#[Object]`)、`build_schema(store) -> Schema<QueryRoot, EmptyMutation, EmptySubscription>`。含 `schema.execute()` 的集成测试:hero 查询 + interface 内联片段(`... on Human`)断言返回 JSON。

**main.rs**:tracing 初始化 → `Store::load("data")` → `build_schema` → axum 路由:`GET /` 返回 GraphiQL 页面、`POST /graphql` 走 `async_graphql_axum::GraphQL` 服务 → 监听 `127.0.0.1:8000`。

**种子数据**:规范经典的 7 个角色 —— Luke(1000)、Vader(1001)、Han(1002)、Leia(1003)、Tarkin(1004)、C-3PO(2000)、R2-D2(2001),带官方 friends 关系与 appearsIn。

**README.md**:快速开始(`cargo run` → 打开 http://localhost:8000)、4-5 个由浅入深的示例查询(基础字段 → 嵌套 friends → 内联片段 → 变量)、上面的 FastFusion 概念对照表、Phase 2-4 路线图。

## 实施步骤

1. `mkdir -p ~/Develop/Study/Rust` 下 `cargo new starwars-graphql`(自带 git init)
2. 写 Cargo.toml 依赖(版本如上,edition 2024)
3. 写 data/humans.json、data/droids.json 种子数据
4. 实现 model.rs + store.rs(含 store 单元测试)
5. 实现 schema.rs(含 schema.execute 集成测试)
6. 实现 main.rs(axum + GraphiQL 装配)
7. `cargo fmt` + `cargo clippy` + `cargo test` 全绿
8. 写 README.md
9. git 提交(Phase 1 完成基线)

## 验证方式

1. `cargo test` —— store 加载/查询 + schema 执行测试通过
2. `cargo run` → 服务起在 8000 端口
3. `curl -X POST http://localhost:8000/graphql -H 'content-type: application/json' -d '{"query":"{ hero(episode: EMPIRE) { name friends { name } } }"}'` → 返回 Luke + 朋友列表
4. 浏览器打开 http://localhost:8000 → GraphiQL 可交互查询,跑通 README 里的全部示例(含 `... on Human` 内联片段验证 interface 分发)

---

## 实施后记(与计划的偏差,学习时留意)

实现与计划几乎一致,只有一处刻意偏差:

- **Human/Droid 没用 `SimpleObject + ComplexObject` 混合式,而是全手写 `#[Object]` impl。**
  原因:`#[derive(Interface)]` 要求每个实现者的 resolver **签名与接口字段声明完全一致**,
  手写 `#[Object]`(每个字段一个 async fn)能精确控制返回类型(`ID`/`&str`/`&[Episode]`),
  与 async-graphql 官方 starwars 示例同构;顺带更清楚地展示了"每个字段都是一个 resolver"。
  `SimpleObject` 风格适合没有接口约束的普通对象 —— 两种风格都值得掌握。

实测结果:6 个测试全绿;实际锁定版本 async-graphql 7.2.1 / axum 0.8.9(与 FastFusion 同版本)。
