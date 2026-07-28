//! GraphQL 层:类型定义 + resolver。
//!
//! 学习重点(与 FastFusion 的对照):
//! - **每个字段都是一个 resolver**:`#[Object]` impl 里的每个 async fn 对应 schema 里的一个字段。
//!   (fusion-graphql 的 resolvers/model/* 做的就是这件事,只是字段来自 UDM 模型、按需动态生成)
//! - **interface 用 enum 建模**:GraphQL 的 `Character` interface 在 Rust 侧是一个枚举,
//!   每个变体是一个实现该接口的对象类型 —— 与 UDM 的 interface model → implementors 同构。
//! - **关联(friends)在 resolver 里解析**:存储层只有 friend_ids(外键),
//!   resolver 从 `ctx` 取出 Store 再查 —— 对应 fusion-graphql 的 edge resolver。
//! - 文档注释(///)会成为 GraphQL schema 里的 description,在 GraphiQL 的 Docs 面板可见。

use async_graphql::{Context, EmptyMutation, EmptySubscription, ID, Interface, Object, Schema};

use crate::model::{CharacterRecord, DroidRecord, Episode, HumanRecord};
use crate::store::Store;

pub type StarWarsSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;

/// 构建 Schema,并把 Store 注入为全局数据(resolver 里用 `ctx.data_unchecked::<Store>()` 取)。
/// 对应 FastFusion:Schema 构建于 fusion-schema,session 数据挂在 FFSessionContext。
pub fn build_schema(store: Store) -> StarWarsSchema {
    Schema::build(QueryRoot, EmptyMutation, EmptySubscription)
        .data(store)
        .finish()
}

/// 人类角色(实现 Character interface)。
///
/// 新类型包装存储记录:GraphQL 对象持有数据,字段如何暴露由下面的 `#[Object]` 决定。
pub struct Human(HumanRecord);

#[Object]
impl Human {
    /// 角色的唯一 ID
    async fn id(&self) -> ID {
        ID(self.0.id.clone())
    }

    /// 角色名字
    async fn name(&self) -> &str {
        &self.0.name
    }

    /// 该角色的朋友们(跨 Human/Droid)
    async fn friends(&self, ctx: &Context<'_>) -> Vec<Character> {
        resolve_friends(ctx.data_unchecked::<Store>(), &self.0.friend_ids)
    }

    /// 出现过的剧集
    async fn appears_in(&self) -> &[Episode] {
        &self.0.appears_in
    }

    /// 母星(Human 特有字段)
    async fn home_planet(&self) -> Option<&str> {
        self.0.home_planet.as_deref()
    }
}

/// 机器人角色(实现 Character interface)。
pub struct Droid(DroidRecord);

#[Object]
impl Droid {
    /// 角色的唯一 ID
    async fn id(&self) -> ID {
        ID(self.0.id.clone())
    }

    /// 角色名字
    async fn name(&self) -> &str {
        &self.0.name
    }

    /// 该角色的朋友们(跨 Human/Droid)
    async fn friends(&self, ctx: &Context<'_>) -> Vec<Character> {
        resolve_friends(ctx.data_unchecked::<Store>(), &self.0.friend_ids)
    }

    /// 出现过的剧集
    async fn appears_in(&self) -> &[Episode] {
        &self.0.appears_in
    }

    /// 主要功能(Droid 特有字段)
    async fn primary_function(&self) -> Option<&str> {
        self.0.primary_function.as_deref()
    }
}

/// GraphQL interface:`interface Character { id name friends appearsIn }`。
///
/// async-graphql 用 enum 建模 interface:变体 = 实现者;
/// `field(...)` 声明公共字段,要求每个变体类型都有**签名完全一致**的 resolver。
/// 查询里可用内联片段(`... on Human`)访问具体类型的专属字段。
#[derive(Interface)]
#[graphql(
    field(name = "id", ty = "ID", desc = "角色的唯一 ID"),
    field(name = "name", ty = "&str", desc = "角色名字"),
    field(name = "friends", ty = "Vec<Character>", desc = "该角色的朋友们"),
    field(name = "appears_in", ty = "&[Episode]", desc = "出现过的剧集")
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

/// 关联解析:按外键批量查 Store。
/// 注意这里每个 friend 单独查一次 —— 教科书式的 N+1 形态,
/// Phase 4 会用 async-graphql 的 DataLoader 优化它。
fn resolve_friends(store: &Store, ids: &[String]) -> Vec<Character> {
    ids.iter()
        .filter_map(|id| store.character(id))
        .map(Character::from)
        .collect()
}

/// 查询根:`type Query` 的每个字段在这里定义。
pub struct QueryRoot;

#[Object]
impl QueryRoot {
    /// 某部剧集的主角:EMPIRE → Luke,省略或其它 → R2-D2(GraphQL 规范示例的约定)
    async fn hero(
        &self,
        ctx: &Context<'_>,
        #[graphql(desc = "省略时返回全传主角 R2-D2")] episode: Option<Episode>,
    ) -> Character {
        ctx.data_unchecked::<Store>().hero(episode).into()
    }

    /// 按 ID 查人类
    async fn human(&self, ctx: &Context<'_>, id: ID) -> Option<Human> {
        ctx.data_unchecked::<Store>()
            .human(id.as_str())
            .cloned()
            .map(Human)
    }

    /// 按 ID 查机器人
    async fn droid(&self, ctx: &Context<'_>, id: ID) -> Option<Droid> {
        ctx.data_unchecked::<Store>()
            .droid(id.as_str())
            .cloned()
            .map(Droid)
    }

    /// 全部角色(按 ID 排序)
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
            Store::load(concat!(env!("CARGO_MANIFEST_DIR"), "/data")).expect("加载种子数据");
        build_schema(store)
    }

    /// hero 查询 + 内联片段:验证 interface 按具体类型分发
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

    /// friends 关联:验证 resolver 从 Store 解析外键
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

    /// 可空字段与不存在的 ID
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
