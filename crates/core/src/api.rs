use serde::{Deserialize, Serialize};

use crate::models::{Difficulty, RecipeDetail, UserPublic};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
}

impl RegisterRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        let email = self.email.trim();
        if email.is_empty() || !email.contains('@') || !email.contains('.') {
            errors.push("Introduce un correo electrónico válido".to_string());
        }
        let username = self.username.trim();
        if username.len() < 3 || username.len() > 32 {
            errors.push("El nombre de usuario debe tener entre 3 y 32 caracteres".to_string());
        }
        if !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            errors.push(
                "El nombre de usuario solo puede contener letras, números, '_' y '-'".to_string(),
            );
        }
        if self.password.len() < 8 {
            errors.push("La contraseña debe tener al menos 8 caracteres".to_string());
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginRequest {
    #[serde(alias = "username", alias = "identifier")]
    pub email: String,
    pub password: String,
}

impl LoginRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.email.trim().is_empty() {
            errors.push("Introduce tu correo electrónico o nombre de usuario".to_string());
        }
        if self.password.is_empty() {
            errors.push("Introduce tu contraseña".to_string());
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub user: UserPublic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateProfileRequest {
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewIngredient {
    pub name: String,
    #[serde(default)]
    pub quantity: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub amount_text: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewInstruction {
    pub text: String,
    pub duration_minutes: Option<i32>,
    pub temperature: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateRecipeRequest {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub prep_time: i32,
    #[serde(default)]
    pub cook_time: i32,
    #[serde(default = "default_servings")]
    pub servings: i32,
    #[serde(default = "default_difficulty")]
    pub difficulty: Difficulty,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub cuisine: String,
    pub image_url: Option<String>,
    #[serde(default)]
    pub source_scan_upload_id: Option<String>,
    #[serde(default)]
    pub ingredients: Vec<NewIngredient>,
    #[serde(default)]
    pub instructions: Vec<NewInstruction>,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_servings() -> i32 {
    1
}

fn default_difficulty() -> Difficulty {
    Difficulty::Medium
}

impl CreateRecipeRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        validate_recipe_fields(
            &self.title,
            self.prep_time,
            self.cook_time,
            self.servings,
            &self.ingredients,
            &self.instructions,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateRecipeRequest {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub prep_time: i32,
    #[serde(default)]
    pub cook_time: i32,
    #[serde(default = "default_servings")]
    pub servings: i32,
    #[serde(default = "default_difficulty")]
    pub difficulty: Difficulty,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub cuisine: String,
    pub image_url: Option<String>,
    #[serde(default)]
    pub source_scan_upload_id: Option<String>,
    #[serde(default)]
    pub ingredients: Vec<NewIngredient>,
    #[serde(default)]
    pub instructions: Vec<NewInstruction>,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl UpdateRecipeRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        validate_recipe_fields(
            &self.title,
            self.prep_time,
            self.cook_time,
            self.servings,
            &self.ingredients,
            &self.instructions,
        )
    }
}

fn validate_recipe_fields(
    title: &str,
    prep_time: i32,
    cook_time: i32,
    servings: i32,
    ingredients: &[NewIngredient],
    instructions: &[NewInstruction],
) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    if title.trim().is_empty() {
        errors.push("Title is required".to_string());
    } else if title.chars().count() > 140 {
        errors.push("Title must be 140 characters or fewer".to_string());
    }
    if prep_time < 0 {
        errors.push("Prep time cannot be negative".to_string());
    }
    if cook_time < 0 {
        errors.push("Cook time cannot be negative".to_string());
    }
    if servings <= 0 {
        errors.push("Servings must be at least 1".to_string());
    }
    for (idx, ing) in ingredients.iter().enumerate() {
        if ing.name.trim().is_empty() {
            errors.push(format!("Ingredient {} name is required", idx + 1));
        }
    }
    for (idx, inst) in instructions.iter().enumerate() {
        if inst.text.trim().is_empty() {
            errors.push(format!("Instruction {} text is required", idx + 1));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeSearchQuery {
    pub q: Option<String>,
    pub difficulty: Option<Difficulty>,
    pub max_cook_time: Option<i32>,
    pub category: Option<String>,
    pub cuisine: Option<String>,
    pub tag: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareLinkResponse {
    pub share_token: String,
    pub share_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateCollectionRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_public: bool,
}

impl CreateCollectionRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        validate_collection_fields(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCollectionRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_public: bool,
}

impl UpdateCollectionRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        validate_collection_fields(&self.name)
    }
}

fn validate_collection_fields(name: &str) -> Result<(), Vec<String>> {
    if name.trim().is_empty() {
        Err(vec!["Collection name is required".to_string()])
    } else if name.chars().count() > 100 {
        Err(vec![
            "Collection name must be 100 characters or fewer".to_string()
        ])
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddRecipeToCollectionRequest {
    pub recipe_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddShoppingItemRequest {
    pub name: String,
    #[serde(default)]
    pub quantity: Option<f64>,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub amount_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddRecipeToShoppingListRequest {
    pub recipe_id: String,
    #[serde(default)]
    pub target_servings: Option<i32>,
    #[serde(default)]
    pub ingredient_names: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleShoppingItemRequest {
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrRecipeDraftResponse {
    pub draft: CreateRecipeRequest,
    #[serde(default)]
    pub drafts: Vec<CreateRecipeRequest>,
    pub source_scan_upload_id: String,
    pub scan_url: String,
}

impl OcrRecipeDraftResponse {
    pub fn into_drafts(self) -> Vec<CreateRecipeRequest> {
        if self.drafts.is_empty() {
            vec![self.draft]
        } else {
            self.drafts
        }
    }
}

pub const MAX_BATCH_RECIPES: usize = 25;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchCreateRecipesRequest {
    pub recipes: Vec<CreateRecipeRequest>,
}

impl BatchCreateRecipesRequest {
    pub fn validate(&self) -> Result<(), Vec<String>> {
        if self.recipes.is_empty() {
            return Err(vec!["At least one recipe is required".to_string()]);
        }
        if self.recipes.len() > MAX_BATCH_RECIPES {
            return Err(vec![format!(
                "A maximum of {MAX_BATCH_RECIPES} recipes can be created at once"
            )]);
        }

        let mut errors = Vec::new();
        for (idx, recipe) in self.recipes.iter().enumerate() {
            if let Err(recipe_errors) = recipe.validate() {
                for err in recipe_errors {
                    errors.push(format!("Recipe {}: {err}", idx + 1));
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchCreateRecipesResponse {
    pub recipes: Vec<RecipeDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paginated<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_recipe(title: &str) -> CreateRecipeRequest {
        CreateRecipeRequest {
            title: title.to_string(),
            description: String::new(),
            prep_time: 5,
            cook_time: 10,
            servings: 2,
            difficulty: Difficulty::Easy,
            category: String::new(),
            cuisine: String::new(),
            image_url: None,
            source_scan_upload_id: None,
            ingredients: Vec::new(),
            instructions: Vec::new(),
            tags: Vec::new(),
        }
    }

    #[test]
    fn ocr_response_into_drafts_uses_drafts_when_present() {
        let r1 = sample_recipe("Receta 1");
        let r2 = sample_recipe("Receta 2");
        let resp = OcrRecipeDraftResponse {
            draft: r1.clone(),
            drafts: vec![r1.clone(), r2.clone()],
            source_scan_upload_id: "u1".to_string(),
            scan_url: "/uploads/u1".to_string(),
        };
        let drafts = resp.into_drafts();
        assert_eq!(drafts, vec![r1, r2]);
    }

    #[test]
    fn ocr_response_into_drafts_falls_back_to_single_draft_when_drafts_empty() {
        let r1 = sample_recipe("Tortilla");
        let resp = OcrRecipeDraftResponse {
            draft: r1.clone(),
            drafts: Vec::new(),
            source_scan_upload_id: "u1".to_string(),
            scan_url: "/uploads/u1".to_string(),
        };
        let drafts = resp.into_drafts();
        assert_eq!(drafts, vec![r1]);
    }

    #[test]
    fn batch_create_request_validation_enforces_bounds_and_per_recipe_rules() {
        let empty = BatchCreateRecipesRequest { recipes: vec![] };
        assert_eq!(
            empty.validate().unwrap_err(),
            vec!["At least one recipe is required"]
        );

        let too_many = BatchCreateRecipesRequest {
            recipes: (0..=MAX_BATCH_RECIPES)
                .map(|i| sample_recipe(&format!("Receta {i}")))
                .collect(),
        };
        assert!(too_many
            .validate()
            .unwrap_err()
            .iter()
            .any(|e| e.contains("maximum of 25")));

        let invalid_item = BatchCreateRecipesRequest {
            recipes: vec![sample_recipe("Válida"), sample_recipe("   ")],
        };
        let errs = invalid_item.validate().unwrap_err();
        assert_eq!(errs, vec!["Recipe 2: Title is required"]);

        let valid = BatchCreateRecipesRequest {
            recipes: vec![sample_recipe("Receta 1"), sample_recipe("Receta 2")],
        };
        assert!(valid.validate().is_ok());
    }
}
