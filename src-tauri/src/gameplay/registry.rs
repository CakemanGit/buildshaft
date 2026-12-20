use serde::Deserialize;
use std::collections::{HashMap, HashSet};
#[derive(Deserialize)]
pub struct DropEntry {
    pub item: String,
    pub chance: f32,
    pub count: [u16; 2],
}
#[derive(Deserialize)]
pub struct Block {
    pub id: u16,
    pub key: String,
    pub hardness: f32,
    pub tool: String,
    pub min_tier: u8,
    pub solid: bool,
    pub layer: String,
    pub opacity: u8,
    pub light: u8,
    pub biome_tint: bool,
    pub textures: HashMap<String, [u8; 2]>,
    pub drops: Vec<DropEntry>,
    #[serde(default)]
    pub fuel_ticks: u32,
}
impl Block {
    pub fn tile(&self, n: usize, state: u16) -> u8 {
        let side = match n {
            0 => "top",
            1 => "bottom",
            _ if [5, 4, 3, 2][(state & 3) as usize] == n => "front",
            _ => "side",
        };
        let pos = (state > 0)
            .then(|| self.textures.get("active"))
            .flatten()
            .or_else(|| self.textures.get(side))
            .or_else(|| self.textures.get("side"))
            .or_else(|| self.textures.get("all"))
            .copied()
            .unwrap_or_default();
        pos[0] + 16 * pos[1]
    }
}
#[derive(Deserialize)]
pub struct Tool {
    #[serde(rename = "type")]
    pub kind: String,
    pub tier: u8,
    pub speed: f32,
    pub durability: u16,
    pub damage: u8,
}
#[derive(Deserialize)]
pub struct Food {
    pub hunger: u8,
    pub saturation: f32,
}
#[derive(Deserialize)]
pub struct Armor {
    pub slot: String,
    pub durability: u16,
    pub defense: u8,
}
#[derive(Deserialize)]
pub struct Item {
    pub id: u16,
    pub key: String,
    pub stack: u16,
    pub tool: Option<Tool>,
    pub armor: Option<Armor>,
    pub food: Option<Food>,
    pub places_block: Option<String>,
    #[serde(default)]
    pub fuel_ticks: u32,
}
#[derive(Deserialize)]
pub struct ResultStack {
    pub item: String,
    pub count: u16,
}
#[derive(Deserialize)]
pub struct Recipe {
    #[serde(default)]
    pub pattern: Vec<String>,
    #[serde(default)]
    pub ingredients: Vec<String>,
    #[serde(default)]
    pub key: HashMap<char, String>,
    pub result: ResultStack,
}
#[derive(Deserialize)]
pub struct Smelt {
    pub input: String,
    pub output: String,
    pub cook_ticks: u32,
}
#[derive(Deserialize)]
pub struct Registry {
    pub blocks: Vec<Block>,
    pub items: Vec<Item>,
    pub crafting_recipes: Vec<Recipe>,
    pub smelting_recipes: Vec<Smelt>,
    pub tags: HashMap<String, Vec<String>>,
}
impl Registry {
    pub fn id(&self, k: &str) -> Option<u16> {
        self.blocks
            .iter()
            .find(|b| b.key == k)
            .map(|b| b.id)
            .or_else(|| self.items.iter().find(|i| i.key == k).map(|i| i.id))
    }
    pub fn block(&self, b: u16) -> &Block {
        self.blocks
            .get((b & 4095) as usize)
            .unwrap_or(&self.blocks[0])
    }
    pub fn item(&self, id: u16) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn key(&self, id: u16) -> &str {
        self.item(id).map_or(&self.block(id).key, |i| &i.key)
    }
}
#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("registry.json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid registry entry: {0}")]
    Invalid(String),
}
pub fn load() -> Result<Registry, RegistryError> {
    let r: Registry = serde_json::from_str(include_str!("../../../registry.json"))?;
    let mut ids = HashSet::new();
    let mut keys = HashSet::new();
    for (i, b) in r.blocks.iter().enumerate() {
        if i != b.id as usize
            || !keys.insert(&b.key)
            || !ids.insert(b.id)
            || b.textures.values().flatten().any(|v| *v >= 16)
        {
            return Err(RegistryError::Invalid(b.key.clone()));
        }
    }
    for v in &r.items {
        if !ids.insert(v.id) || !keys.insert(&v.key) {
            return Err(RegistryError::Invalid(v.key.clone()));
        }
    }
    for k in r
        .crafting_recipes
        .iter()
        .flat_map(|c| {
            c.ingredients
                .iter()
                .chain(c.key.values())
                .chain([&c.result.item])
        })
        .chain(
            r.blocks
                .iter()
                .flat_map(|b| b.drops.iter().map(|d| &d.item)),
        )
        .chain(
            r.smelting_recipes
                .iter()
                .flat_map(|s| [&s.input, &s.output]),
        )
        .chain(r.tags.values().flatten())
    {
        if !keys.contains(k) && !k.strip_prefix('#').is_some_and(|s| r.tags.contains_key(s)) {
            return Err(RegistryError::Invalid(k.clone()));
        }
    }
    Ok(r)
}
#[test]
fn registry_links() -> Result<(), RegistryError> {
    let r = load()?;
    assert_eq!(r.block(2).tile(0, 0), 0);
    assert_eq!(r.id("stone"), Some(1));
    Ok(())
}
