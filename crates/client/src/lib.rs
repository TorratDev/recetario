use recetario_core::{
    AddRecipeToCollectionRequest, AddRecipeToShoppingListRequest, AddShoppingItemRequest,
    ApiErrorBody, AuthResponse, BatchCreateRecipesRequest, BatchCreateRecipesResponse, Collection,
    CreateCollectionRequest, CreateRecipeRequest, LoginRequest, Paginated, RecipeDetail,
    RecipeSearchQuery, RecipeSummary, RefreshRequest, RegisterRequest, ShareLinkResponse,
    ShoppingListItem, ToggleShoppingItemRequest, UpdateCollectionRequest, UpdateRecipeRequest,
};
use reqwest::{Client, Method, RequestBuilder, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("api error ({status}): {body:?}")]
    Api {
        status: StatusCode,
        body: ApiErrorBody,
    },
    #[error("unexpected response ({status}): {text}")]
    Unexpected { status: StatusCode, text: String },
}

#[derive(Clone, Debug)]
pub struct RecetarioClient {
    http: Client,
    base_url: String,
    access_token: Option<String>,
}

impl RecetarioClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        Self {
            http: Client::new(),
            base_url,
            access_token: None,
        }
    }

    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.access_token = Some(token.into());
        self
    }

    pub fn set_token(&mut self, token: Option<String>) {
        self.access_token = token;
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.http.request(method, url);
        if let Some(token) = &self.access_token {
            req = req.bearer_auth(token);
        }
        req
    }

    async fn send_json<T: DeserializeOwned>(
        &self,
        req: RequestBuilder,
    ) -> Result<T, ClientError> {
        let resp = req.send().await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(resp.json::<T>().await?);
        }
        let text = resp.text().await.unwrap_or_default();
        if let Ok(body) = serde_json::from_str::<ApiErrorBody>(&text) {
            return Err(ClientError::Api { status, body });
        }
        Err(ClientError::Unexpected { status, text })
    }

    async fn send_empty(&self, req: RequestBuilder) -> Result<(), ClientError> {
        let resp = req.send().await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        let text = resp.text().await.unwrap_or_default();
        if let Ok(body) = serde_json::from_str::<ApiErrorBody>(&text) {
            return Err(ClientError::Api { status, body });
        }
        Err(ClientError::Unexpected { status, text })
    }

    fn json_req<B: Serialize>(&self, method: Method, path: &str, body: &B) -> RequestBuilder {
        self.request(method, path).json(body)
    }

    pub async fn health(&self) -> Result<(), ClientError> {
        self.send_empty(self.request(Method::GET, "/healthz")).await
    }

    pub async fn register(&self, req: &RegisterRequest) -> Result<AuthResponse, ClientError> {
        self.send_json(self.json_req(Method::POST, "/api/v1/auth/register", req))
            .await
    }

    pub async fn login(&self, req: &LoginRequest) -> Result<AuthResponse, ClientError> {
        self.send_json(self.json_req(Method::POST, "/api/v1/auth/login", req))
            .await
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<AuthResponse, ClientError> {
        let req = RefreshRequest {
            refresh_token: refresh_token.to_string(),
        };
        self.send_json(self.json_req(Method::POST, "/api/v1/auth/refresh", &req))
            .await
    }

    pub async fn list_recipes(
        &self,
        query: &RecipeSearchQuery,
    ) -> Result<Paginated<RecipeSummary>, ClientError> {
        let mut req = self.request(Method::GET, "/api/v1/recipes");
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(q) = &query.q {
            params.push(("q", q.clone()));
        }
        if let Some(diff) = query.difficulty {
            params.push(("difficulty", diff.as_str().to_string()));
        }
        if let Some(max_cook) = query.max_cook_time {
            params.push(("max_cook_time", max_cook.to_string()));
        }
        if let Some(cat) = &query.category {
            params.push(("category", cat.clone()));
        }
        if let Some(cuisine) = &query.cuisine {
            params.push(("cuisine", cuisine.clone()));
        }
        if let Some(tag) = &query.tag {
            params.push(("tag", tag.clone()));
        }
        if let Some(limit) = query.limit {
            params.push(("limit", limit.to_string()));
        }
        if let Some(offset) = query.offset {
            params.push(("offset", offset.to_string()));
        }
        if !params.is_empty() {
            req = req.query(&params);
        }
        self.send_json(req).await
    }

    pub async fn get_recipe(&self, id: &str) -> Result<RecipeDetail, ClientError> {
        self.send_json(self.request(Method::GET, &format!("/api/v1/recipes/{id}")))
            .await
    }

    pub async fn create_recipe(
        &self,
        req: &CreateRecipeRequest,
    ) -> Result<RecipeDetail, ClientError> {
        self.send_json(self.json_req(Method::POST, "/api/v1/recipes", req))
            .await
    }

    pub async fn create_recipes_batch(
        &self,
        req: &BatchCreateRecipesRequest,
    ) -> Result<BatchCreateRecipesResponse, ClientError> {
        self.send_json(self.json_req(Method::POST, "/api/v1/recipes/batch", req))
            .await
    }

    pub async fn update_recipe(
        &self,
        id: &str,
        req: &UpdateRecipeRequest,
    ) -> Result<RecipeDetail, ClientError> {
        self.send_json(self.json_req(Method::PUT, &format!("/api/v1/recipes/{id}"), req))
            .await
    }

    pub async fn delete_recipe(&self, id: &str) -> Result<(), ClientError> {
        self.send_empty(self.request(Method::DELETE, &format!("/api/v1/recipes/{id}")))
            .await
    }

    pub async fn list_collections(&self) -> Result<Vec<Collection>, ClientError> {
        self.send_json(self.request(Method::GET, "/api/v1/collections"))
            .await
    }

    pub async fn create_collection(
        &self,
        req: &CreateCollectionRequest,
    ) -> Result<Collection, ClientError> {
        self.send_json(self.json_req(Method::POST, "/api/v1/collections", req))
            .await
    }

    pub async fn update_collection(
        &self,
        id: &str,
        req: &UpdateCollectionRequest,
    ) -> Result<Collection, ClientError> {
        self.send_json(self.json_req(Method::PUT, &format!("/api/v1/collections/{id}"), req))
            .await
    }

    pub async fn delete_collection(&self, id: &str) -> Result<(), ClientError> {
        self.send_empty(self.request(Method::DELETE, &format!("/api/v1/collections/{id}")))
            .await
    }

    pub async fn add_recipe_to_collection(
        &self,
        collection_id: &str,
        recipe_id: &str,
    ) -> Result<(), ClientError> {
        let body = AddRecipeToCollectionRequest {
            recipe_id: recipe_id.to_string(),
        };
        self.send_empty(self.json_req(
            Method::POST,
            &format!("/api/v1/collections/{collection_id}/recipes"),
            &body,
        ))
        .await
    }

    pub async fn create_share_link(
        &self,
        recipe_id: &str,
    ) -> Result<ShareLinkResponse, ClientError> {
        self.send_json(self.request(Method::POST, &format!("/api/v1/recipes/{recipe_id}/share")))
            .await
    }

    pub async fn get_shared_recipe(&self, token: &str) -> Result<RecipeDetail, ClientError> {
        self.send_json(self.request(Method::GET, &format!("/api/v1/shared/{token}")))
            .await
    }

    pub async fn list_shopping_items(&self) -> Result<Vec<ShoppingListItem>, ClientError> {
        self.send_json(self.request(Method::GET, "/api/v1/shopping-list"))
            .await
    }

    pub async fn add_shopping_item(
        &self,
        req: &AddShoppingItemRequest,
    ) -> Result<ShoppingListItem, ClientError> {
        self.send_json(self.json_req(Method::POST, "/api/v1/shopping-list/items", req))
            .await
    }

    pub async fn add_recipe_to_shopping_list(
        &self,
        req: &AddRecipeToShoppingListRequest,
    ) -> Result<Vec<ShoppingListItem>, ClientError> {
        self.send_json(self.json_req(Method::POST, "/api/v1/shopping-list/from-recipe", req))
            .await
    }

    pub async fn toggle_shopping_item(
        &self,
        id: &str,
        checked: bool,
    ) -> Result<ShoppingListItem, ClientError> {
        self.send_json(self.json_req(
            Method::PATCH,
            &format!("/api/v1/shopping-list/items/{id}"),
            &ToggleShoppingItemRequest { checked },
        ))
        .await
    }
}
