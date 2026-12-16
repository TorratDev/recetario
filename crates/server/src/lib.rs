pub mod auth;
pub mod db;
pub mod error;
pub mod routes;

use axum::body::Body;
use axum::extract::{FromRef, State};
use axum::http::header::{ACCEPT, AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{HeaderValue, Method, Request};
use axum::response::IntoResponse;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use leptos::config::LeptosOptions;
use leptos::prelude::provide_context;
use leptos_axum::{generate_route_list, handle_server_fns_with_context, LeptosRoutes};
use recetario_core::CurrentUser;
use recetario_web::{shell, App};
use sqlx::SqlitePool;
use std::path::PathBuf;
use tower_http::cors::CorsLayer;
use tower_http::limit::RequestBodyLimitLayer;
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
        Self {
            pool,
            jwt_secret,
            leptos_options,
            upload_dir,
            ollama_url,
            ollama_vision_model,
            http_client: reqwest::Client::new(),
        }
    }
}

pub fn default_leptos_options() -> LeptosOptions {
    LeptosOptions::builder()
        .output_name("recetario-web")
        .site_pkg_dir("pkg")
        .build()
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
    let pool_for_ssr = state.pool.clone();

    Router::new()
        .route("/healthz", get(routes::health::healthz))
        .route("/assets/hero-kitchen.png", get(serve_hero_kitchen))
        .route("/assets/notebook-craft.png", get(serve_notebook_craft))
        .route("/uploads/{id}", get(routes::uploads::serve_upload))
        .route(
            "/fn/{*fn_name}",
            post(server_fn_handler).get(server_fn_handler),
        )
        .nest("/api/v1", api_v1)
        .leptos_routes_with_context(
            &state,
            leptos_routes,
            move || {
                provide_context(pool_for_ssr.clone());
                provide_context(Option::<CurrentUser>::None);
            },
            {
                let opts = opts.clone();
                move || shell(opts.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler::<AppState, _>(shell))
        .layer(RequestBodyLimitLayer::new(12 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
