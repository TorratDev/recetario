use crate::cache::LocalCache;
use recetario_client::RecetarioClient;
use recetario_core::{
    AddRecipeToShoppingListRequest, Difficulty, Ingredient, RecipeDetail, RecipeSearchQuery,
    RecipeSummary, ShoppingListItem,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveTab {
    Recetas,
    ListaCompra,
}

pub struct DesktopStore {
    pub client: RecetarioClient,
    pub cache: LocalCache,
    pub active_tab: ActiveTab,
    pub recipes: Vec<RecipeSummary>,
    pub selected_recipe: Option<RecipeDetail>,
    pub target_servings: i32,
    pub cook_mode: bool,
    pub cook_step: usize,
    pub shopping_items: Vec<ShoppingListItem>,
    pub offline_mode: bool,
    pub status_message: Option<String>,
}

impl DesktopStore {
    pub fn new() -> Self {
        let base_url = std::env::var("RECETARIO_API_URL")
            .unwrap_or_else(|_| "http://localhost:8080".to_string());
        let mut client = RecetarioClient::new(base_url);
        if let Ok(token) = std::env::var("RECETARIO_TOKEN")
            && !token.trim().is_empty()
        {
            client = client.with_token(token);
        }
        let mut store = Self {
            client,
            cache: LocalCache::new(),
            active_tab: ActiveTab::Recetas,
            recipes: Vec::new(),
            selected_recipe: None,
            target_servings: 1,
            cook_mode: false,
            cook_step: 0,
            shopping_items: Vec::new(),
            offline_mode: false,
            status_message: None,
        };
        store.load_initial_from_cache();
        store
    }

    pub fn load_initial_from_cache(&mut self) {
        self.recipes = self.cache.load_recipes();
        self.shopping_items = self.cache.load_shopping_list();
    }

    pub async fn sync_recipes(&mut self) {
        let query = RecipeSearchQuery {
            limit: Some(50),
            ..Default::default()
        };
        match self.client.list_recipes(&query).await {
            Ok(page) => {
                self.recipes = page.items;
                self.cache.save_recipes(&self.recipes);
                self.offline_mode = false;
                self.status_message = Some(format!("{} recetas sincronizadas", self.recipes.len()));
            }
            Err(_) => {
                self.recipes = self.cache.load_recipes();
                self.offline_mode = true;
                self.status_message = Some("Modo sin conexión (caché local)".to_string());
            }
        }
    }

    pub async fn open_recipe(&mut self, id: &str) {
        match self.client.get_recipe(id).await {
            Ok(detail) => {
                self.target_servings = detail.servings.max(1);
                self.cook_mode = false;
                self.cook_step = 0;
                self.cache.save_recipe_detail(&detail);
                self.selected_recipe = Some(detail);
                self.offline_mode = false;
            }
            Err(_) => {
                if let Some(cached) = self.cache.load_recipe_detail(id) {
                    self.target_servings = cached.servings.max(1);
                    self.cook_mode = false;
                    self.cook_step = 0;
                    self.selected_recipe = Some(cached);
                    self.offline_mode = true;
                    self.status_message = Some("Mostrando receta desde caché local".to_string());
                } else {
                    self.offline_mode = true;
                    self.status_message =
                        Some("No se pudo cargar la receta sin conexión".to_string());
                }
            }
        }
    }

    pub async fn sync_shopping_list(&mut self) {
        match self.client.list_shopping_items().await {
            Ok(items) => {
                self.shopping_items = items;
                self.cache.save_shopping_list(&self.shopping_items);
                self.offline_mode = false;
            }
            Err(_) => {
                self.shopping_items = self.cache.load_shopping_list();
                self.offline_mode = true;
                self.status_message = Some("Lista cargada desde caché local".to_string());
            }
        }
    }

    pub async fn add_selected_recipe_to_shopping_list(&mut self) {
        let Some(recipe) = &self.selected_recipe else {
            return;
        };
        let req = AddRecipeToShoppingListRequest {
            recipe_id: recipe.id.clone(),
            target_servings: Some(self.target_servings),
            ingredient_names: None,
        };
        match self.client.add_recipe_to_shopping_list(&req).await {
            Ok(added) => {
                self.status_message = Some(format!(
                    "Se añadieron {} ingredientes a la lista de la compra",
                    added.len()
                ));
                self.sync_shopping_list().await;
            }
            Err(e) => {
                self.status_message = Some(format!("No se pudo añadir a la lista: {e}"));
            }
        }
    }

    pub async fn toggle_shopping_item(&mut self, id: &str, checked: bool) {
        if let Some(item) = self.shopping_items.iter_mut().find(|i| i.id == id) {
            item.checked = checked;
        }
        self.cache.save_shopping_list(&self.shopping_items);
        if self.client.toggle_shopping_item(id, checked).await.is_err() {
            self.offline_mode = true;
            self.status_message = Some("Cambio guardado localmente (sin conexión)".to_string());
        }
    }

    pub fn increment_servings(&mut self) {
        self.target_servings += 1;
    }

    pub fn decrement_servings(&mut self) {
        if self.target_servings > 1 {
            self.target_servings -= 1;
        }
    }

    pub fn toggle_cook_mode(&mut self) {
        self.cook_mode = !self.cook_mode;
        self.cook_step = 0;
    }

    pub fn next_step(&mut self) {
        if let Some(recipe) = &self.selected_recipe {
            let max = recipe.instructions.len().saturating_sub(1);
            if self.cook_step < max {
                self.cook_step += 1;
            }
        }
    }

    pub fn prev_step(&mut self) {
        if self.cook_step > 0 {
            self.cook_step -= 1;
        }
    }

    pub fn format_scaled_ingredient(&self, ing: &Ingredient) -> String {
        let base = self
            .selected_recipe
            .as_ref()
            .map(|r| r.servings.max(1))
            .unwrap_or(1);
        let scale = f64::from(self.target_servings) / f64::from(base);
        match ing.quantity {
            Some(q) => {
                let scaled = ((q * scale) * 100.0).round() / 100.0;
                if ing.unit.is_empty() {
                    format!("{} — {scaled}", ing.name)
                } else {
                    format!("{} — {scaled} {}", ing.name, ing.unit)
                }
            }
            None => {
                if !ing.amount_text.is_empty() {
                    format!("{} — {}", ing.name, ing.amount_text)
                } else {
                    ing.name.clone()
                }
            }
        }
    }
}

impl Default for DesktopStore {
    fn default() -> Self {
        Self::new()
    }
}

pub fn difficulty_es(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Fácil",
        Difficulty::Medium => "Media",
        Difficulty::Hard => "Difícil",
    }
}
