//! 内存数据存储:启动时从 JSON 文件加载,建 HashMap 索引。
//!
//! - Phase 2 计划:把 JSON 换成 parquet(arrow/parquet crate),本模块的对外方法签名不变。
//! - 在 FastFusion 中的对应物:极简版的「session 数据上下文」——
//!   resolver 通过 `ctx.data::<Store>()` 拿到它,就像 fusion-graphql 从 FFSessionContext 取数据。

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context as _, Result};

use crate::model::{CharacterRecord, DroidRecord, Episode, HumanRecord};

pub struct Store {
    humans: HashMap<String, HumanRecord>,
    droids: HashMap<String, DroidRecord>,
}

impl Store {
    /// 从 `data_dir` 读取 humans.json / droids.json。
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

    /// 跨两张"表"按 ID 查找 —— friends 关联解析用。
    pub fn character(&self, id: &str) -> Option<CharacterRecord> {
        self.humans
            .get(id)
            .cloned()
            .map(CharacterRecord::Human)
            .or_else(|| self.droids.get(id).cloned().map(CharacterRecord::Droid))
    }

    /// GraphQL 规范的经典约定:EMPIRE 的主角是 Luke(1000),其它情况是 R2-D2(2001)。
    pub fn hero(&self, episode: Option<Episode>) -> CharacterRecord {
        match episode {
            Some(Episode::Empire) => self.character("1000"),
            _ => self.character("2001"),
        }
        .expect("种子数据必须包含 1000(Luke)与 2001(R2-D2)")
    }

    /// 全部角色,按 ID 排序保证输出稳定。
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
    let text =
        std::fs::read_to_string(path).with_context(|| format!("读取 {} 失败", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("解析 {} 失败", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::load(concat!(env!("CARGO_MANIFEST_DIR"), "/data")).expect("加载种子数据")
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
