use recetario_core::{RecipeDetail, RecipeSummary, ShoppingListItem};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct LocalCache {
    dir: PathBuf,
}

impl LocalCache {
    pub fn new() -> Self {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("recetario");
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    fn read_json<T: DeserializeOwned>(&self, filename: &str) -> Option<T> {
        let path = self.dir.join(filename);
        let data = std::fs::read(&path).ok()?;
        serde_json::from_slice(&data).ok()
    }

    fn write_json<T: Serialize>(&self, filename: &str, value: &T) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(bytes) = serde_json::to_vec_pretty(value) {
            let _ = std::fs::write(self.dir.join(filename), bytes);
        }
    }

    pub fn save_recipes(&self, recipes: &[RecipeSummary]) {
        self.write_json("recipes.json", &recipes);
    }

    pub fn load_recipes(&self) -> Vec<RecipeSummary> {
        self.read_json("recipes.json").unwrap_or_default()
    }

    pub fn save_recipe_detail(&self, detail: &RecipeDetail) {
        let safe_id: String = detail
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if !safe_id.is_empty() {
            self.write_json(&format!("recipe_{safe_id}.json"), detail);
        }
    }

    pub fn load_recipe_detail(&self, id: &str) -> Option<RecipeDetail> {
        let safe_id: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        if safe_id.is_empty() {
            return None;
        }
        self.read_json(&format!("recipe_{safe_id}.json"))
    }

    pub fn save_shopping_list(&self, items: &[ShoppingListItem]) {
        self.write_json("shopping_list.json", &items);
    }

    pub fn load_shopping_list(&self) -> Vec<ShoppingListItem> {
        self.read_json("shopping_list.json").unwrap_or_default()
    }
}

impl Default for LocalCache {
    fn default() -> Self {
        Self::new()
    }
}
