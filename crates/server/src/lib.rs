pub mod auth;
pub mod db;
pub mod error;
pub mod ollama;
pub mod pdf;
pub mod routes;

use axum::body::Body;
use axum::extract::{FromRef, State};
use axum::http::header::{ACCEPT, AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderValue, Method, Request};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{delete, get, patch, post};
use axum::Router;
use leptos::config::LeptosOptions;
use leptos::prelude::provide_context;
use leptos_axum::{
    generate_route_list, handle_server_fns_with_context, render_app_to_stream_with_context,
    LeptosRoutes,
};
use recetario_core::CurrentUser;
use recetario_web::{shell, App};
use sqlx::SqlitePool;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

use crate::auth::OptionalAuthUser;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub jwt_secret: String,
    pub leptos_options: LeptosOptions,
    pub upload_dir: PathBuf,
    pub ollama_url: String,
    pub ollama_vision_model: String,
    pub http_client: reqwest::Client,
    pub ollama: Arc<ollama::OllamaManager>,
}

impl FromRef<AppState> for LeptosOptions {
    fn from_ref(state: &AppState) -> Self {
        state.leptos_options.clone()
    }
}

impl AppState {
    pub fn new(
        pool: SqlitePool,
        jwt_secret: String,
        leptos_options: LeptosOptions,
        upload_dir: PathBuf,
        ollama_url: String,
        ollama_vision_model: String,
    ) -> Self {
        let http_client = reqwest::Client::new();
        let ollama = Arc::new(ollama::OllamaManager::new(
            ollama_url.clone(),
            ollama_vision_model.clone(),
            false,
            false,
            http_client.clone(),
        ));
        Self {
            pool,
            jwt_secret,
            leptos_options,
            upload_dir,
            ollama_url,
            ollama_vision_model,
            http_client,
            ollama,
        }
    }

    pub fn with_ollama_management(
        mut self,
        auto_start: bool,
        auto_pull: bool,
        keep_alive: String,
    ) -> Self {
        self.ollama = Arc::new(
            ollama::OllamaManager::new(
                self.ollama_url.clone(),
                self.ollama_vision_model.clone(),
                auto_start,
                auto_pull,
                self.http_client.clone(),
            )
            .with_keep_alive(keep_alive),
        );
        self
    }
}

pub fn default_leptos_options() -> LeptosOptions {
    let site_root = std::env::var("SITE_ROOT").unwrap_or_else(|_| "target/site".to_string());
    LeptosOptions::builder()
        .output_name("recetario-web")
        .site_root(site_root)
        .site_pkg_dir("pkg")
        .build()
}

fn is_auth_only_path(path: &str) -> bool {
    matches!(path, "/recipes/new" | "/shopping-list" | "/collections")
}

fn is_guest_only_path(path: &str) -> bool {
    matches!(path, "/login" | "/register")
}

fn encode_next_param(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char);
            }
            _ => {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

async fn leptos_ssr_handler(
    State(state): State<AppState>,
    OptionalAuthUser(auth): OptionalAuthUser,
    req: Request<Body>,
) -> Response {
    let path = req.uri().path();

    if auth.is_none() && is_auth_only_path(path) {
        let next = req
            .uri()
            .path_and_query()
            .map(|pq| pq.as_str())
            .unwrap_or(path);
        let location = format!("/login?next={}", encode_next_param(next));
        return Redirect::to(&location).into_response();
    }

    if auth.is_some() && is_guest_only_path(path) {
        return Redirect::to("/recipes").into_response();
    }

    let pool = state.pool.clone();
    let opts = state.leptos_options.clone();
    let current_user = auth.map(|u| CurrentUser {
        id: u.user_id,
        email: u.email,
        is_admin: u.is_admin,
    });

    render_app_to_stream_with_context(
        move || {
            provide_context(pool.clone());
            provide_context(current_user.clone());
        },
        move || shell(opts.clone()),
    )(req)
    .await
}

async fn server_fn_handler(
    State(state): State<AppState>,
    OptionalAuthUser(auth): OptionalAuthUser,
    req: Request<Body>,
) -> impl IntoResponse {
    let pool = state.pool.clone();
    let current_user = auth.map(|u| CurrentUser {
        id: u.user_id,
        email: u.email,
        is_admin: u.is_admin,
    });
    handle_server_fns_with_context(
        move || {
            provide_context(pool.clone());
            provide_context(current_user.clone());
        },
        req,
    )
    .await
}

async fn serve_hero_kitchen() -> impl IntoResponse {
    (
        [
            (CONTENT_TYPE, "image/png"),
            (CACHE_CONTROL, "public, max-age=86400"),
        ],
        include_bytes!("../../web/assets/hero-kitchen.png").as_slice(),
    )
}

async fn serve_notebook_craft() -> impl IntoResponse {
    (
        [
            (CONTENT_TYPE, "image/png"),
            (CACHE_CONTROL, "public, max-age=86400"),
        ],
        include_bytes!("../../web/assets/notebook-craft.png").as_slice(),
    )
}

pub fn build_router(state: AppState) -> Router {
    let leptos_routes = generate_route_list(App);

    let api_v1 = Router::new()
        .route("/auth/register", post(routes::auth::register))
        .route("/auth/login", post(routes::auth::login))
        .route("/auth/refresh", post(routes::auth::refresh))
        .route("/auth/logout", post(routes::auth::logout))
        .route(
            "/users/me",
            get(routes::users::get_me).put(routes::users::update_me),
        )
        .route(
            "/recipes",
            get(routes::recipes::list_recipes).post(routes::recipes::create_recipe),
        )
        .route(
            "/recipes/ocr",
            post(routes::ocr::scan_handwritten_recipe),
        )
        .route(
            "/recipes/batch",
            post(routes::recipes::create_recipes_batch),
        )
        .route(
            "/recipes/{id}",
            get(routes::recipes::get_recipe)
                .put(routes::recipes::update_recipe)
                .delete(routes::recipes::delete_recipe),
        )
        .route(
            "/recipes/{id}/share",
            post(routes::recipes::create_share_link).delete(routes::recipes::revoke_share_link),
        )
        .route("/shared/{token}", get(routes::recipes::get_shared_recipe))
        .route(
            "/collections",
            get(routes::collections::list_collections).post(routes::collections::create_collection),
        )
        .route(
            "/collections/{id}",
            get(routes::collections::get_collection)
                .put(routes::collections::update_collection)
                .delete(routes::collections::delete_collection),
        )
        .route(
            "/collections/{id}/recipes",
            post(routes::collections::add_recipe),
        )
        .route(
            "/collections/{id}/recipes/{recipe_id}",
            delete(routes::collections::remove_recipe),
        )
        .route("/shopping-list", get(routes::shopping_list::list_items))
        .route(
            "/shopping-list/items",
            post(routes::shopping_list::add_item),
        )
        .route(
            "/shopping-list/items/{id}",
            patch(routes::shopping_list::toggle_item)
                .delete(routes::shopping_list::delete_item),
        )
        .route(
            "/shopping-list/from-recipe",
            post(routes::shopping_list::add_from_recipe),
        )
        .route(
            "/shopping-list/checked",
            delete(routes::shopping_list::clear_checked),
        )
        .route("/uploads", post(routes::uploads::upload_image))
        .route("/uploads/{id}", delete(routes::uploads::delete_upload));

    let cors = CorsLayer::new()
        .allow_origin([
            HeaderValue::from_static("http://localhost:3000"),
            HeaderValue::from_static("http://localhost:8080"),
        ])
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE, ACCEPT])
        .allow_credentials(true);

    let opts = state.leptos_options.clone();
    let pkg_dir = format!("{}/{}", opts.site_root, opts.site_pkg_dir);

    Router::new()
        .route("/healthz", get(routes::health::healthz))
        .route("/assets/hero-kitchen.png", get(serve_hero_kitchen))
        .route("/assets/notebook-craft.png", get(serve_notebook_craft))
        .route("/uploads/{id}", get(routes::uploads::serve_upload))
        .nest_service("/pkg", ServeDir::new(pkg_dir))
        .route(
            "/fn/{*fn_name}",
            post(server_fn_handler).get(server_fn_handler),
        )
        .nest("/api/v1", api_v1)
        .route("/login", post(routes::auth::login_form))
        .route("/register", post(routes::auth::register_form))
        .route("/logout", post(routes::auth::logout_form))
        .leptos_routes_with_handler(leptos_routes, get(leptos_ssr_handler))
        .fallback(leptos_axum::file_and_error_handler::<AppState, _>(shell))
        .layer(RequestBodyLimitLayer::new(22 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
