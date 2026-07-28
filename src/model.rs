//! 存储层的数据记录(与 JSON 文件一一对应)。
//!
//! 分层约定:本文件只关心"数据长什么样"(serde 反序列化),
//! GraphQL 如何暴露这些数据是 `schema.rs` 的职责 ——
//! 这对应 FastFusion 里「存储 schema(snapshot/parquet)≠ API schema(GraphQL)」的分层。

use async_graphql::Enum;
use serde::Deserialize;

/// 星战三部曲剧集。
///
/// 同一个类型同时挂两个 derive:
/// - `Deserialize`:从 JSON 数据文件读("NEW_HOPE" 等字符串)
/// - `async_graphql::Enum`:直接作为 GraphQL enum 暴露
///   (async-graphql 会自动把变体名转成 SCREAMING_SNAKE_CASE,与 GraphQL 惯例一致)
#[derive(Enum, Deserialize, Copy, Clone, Eq, PartialEq, Debug)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Episode {
    /// 第四部:新希望
    NewHope,
    /// 第五部:帝国反击战
    Empire,
    /// 第六部:绝地归来
    Jedi,
}

/// data/humans.json 中的一行记录。
#[derive(Deserialize, Clone, Debug)]
pub struct HumanRecord {
    pub id: String,
    pub name: String,
    /// 朋友只存 ID(外键),关联解析发生在 GraphQL resolver 里
    #[serde(default)]
    pub friend_ids: Vec<String>,
    #[serde(default)]
    pub appears_in: Vec<Episode>,
    pub home_planet: Option<String>,
}

/// data/droids.json 中的一行记录。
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

/// 跨两张"表"的统一视图 —— `Store::character` / `all_characters` 的返回类型。
/// `schema.rs` 会把它转换成 GraphQL 的 `Character` interface。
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
