use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use leptos::server_fn::ServerFn;
use recetario_core::{
    AddRecipeToCollectionRequest, Collection, CollectionDetail, CreateCollectionRequest,
    CreateRecipeRequest, Difficulty, RecipeDetail, UpdateCollectionRequest,
};
use recetario_server::{build_router, db, default_leptos_options, AppState};
use recetario_web::server_fns::{
    AddRecipeToCollectionFn, CreateCollectionFn, DeleteCollectionFn, GetCollectionDetailFn,
    ListCollectionsFn, RemoveRecipeFromCollectionFn, UpdateCollectionFn,
};
use std::path::PathBuf;
use tower::ServiceExt;
use uuid::Uuid;

async fn test_app(upload_dir: PathBuf) -> axum::Router {
    let pool = db::create_pool("sqlite::memory:")
        .await
        .expect("in-memory sqlite pool");
    let state = AppState::new(
        pool,
        "test-secret".to_string(),
        default_leptos_options(),
        upload_dir,
        "http://localhost:11434".to_string(),
        "qwen2.5vl".to_string(),
    );
    build_router(state)
}

fn extract_auth_cookie(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|raw| {
            let pair = raw.split(';').next()?.trim();
            if pair.starts_with("auth_token=") {
                Some(pair.to_string())
            } else {
                None
            }
        })
}

async fn register_user_cookie(app: &axum::Router, email: &str, username: &str) -> String {
    let body = serde_json::json!({
        "email": email,
        "username": username,
        "password": "password123"
    })
    .to_string();
    let reg_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap();
    let resp = app.clone().oneshot(reg_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    extract_auth_cookie(resp.headers()).expect("auth_token cookie")
}

async fn create_sample_recipe(app: &axum::Router, cookie: &str, title: &str) -> RecipeDetail {
    let payload = CreateRecipeRequest {
        title: title.to_string(),
        description: "Receta de prueba".to_string(),
        prep_time: 10,
        cook_time: 20,
        servings: 2,
        difficulty: Difficulty::Easy,
        category: "Principal".to_string(),
        cuisine: "Casera".to_string(),
        image_url: None,
        source_scan_upload_id: None,
        ingredients: vec![],
        instructions: vec![],
        tags: vec![],
    };
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/recipes")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie)
        .body(Body::from(serde_json::to_vec(&payload).unwrap()))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn rest_collections_crud_recipes_and_isolation() {
    let temp_dir = std::env::temp_dir().join(format!("recetario-col-rest-{}", Uuid::new_v4()));
    let app = test_app(temp_dir.clone()).await;
    let cookie_a = register_user_cookie(&app, "a@example.com", "user_a").await;
    let cookie_b = register_user_cookie(&app, "b@example.com", "user_b").await;

    let recipe = create_sample_recipe(&app, &cookie_a, "Paella valenciana").await;

    // Create private collection
    let create_req = CreateCollectionRequest {
        name: "Domingos".to_string(),
        description: "Para compartir".to_string(),
        is_public: false,
    };
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/collections")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(serde_json::to_vec(&create_req).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created: Collection = serde_json::from_slice(
        &resp.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(created.name, "Domingos");

    // Add recipe
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/collections/{}/recipes", created.id))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(
                    serde_json::to_vec(&AddRecipeToCollectionRequest {
                        recipe_id: recipe.id.clone(),
                    })
                    .unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    // List collections includes recipe_ids
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/collections")
                .header(header::COOKIE, &cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let list: Vec<Collection> = serde_json::from_slice(
        &resp.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].recipe_ids, vec![recipe.id.clone()]);

    // User B cannot view private collection or mutate it
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/collections/{}", created.id))
                .header(header::COOKIE, &cookie_b)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/collections/{}", created.id))
                .header(header::COOKIE, &cookie_b)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // User A updates to public
    let update_req = UpdateCollectionRequest {
        name: "Domingos en familia".to_string(),
        description: "Actualizada".to_string(),
        is_public: true,
    };
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/v1/collections/{}", created.id))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(serde_json::to_vec(&update_req).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let updated: Collection = serde_json::from_slice(
        &resp.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert!(updated.is_public);
    assert_eq!(updated.name, "Domingos en familia");

    // User B can now read public collection
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/collections/{}", created.id))
                .header(header::COOKIE, &cookie_b)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Remove recipe & delete collection
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!(
                    "/api/v1/collections/{}/recipes/{}",
                    created.id, recipe.id
                ))
                .header(header::COOKIE, &cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    let resp = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/v1/collections/{}", created.id))
                .header(header::COOKIE, &cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::NO_CONTENT);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn server_fn_and_ssr_collections_flow() {
    let temp_dir = std::env::temp_dir().join(format!("recetario-col-ssr-{}", Uuid::new_v4()));
    let app = test_app(temp_dir.clone()).await;
    let cookie = register_user_cookie(&app, "chef_col@example.com", "chef_col").await;
    let cookie_other = register_user_cookie(&app, "other@example.com", "other_user").await;

    let recipe = create_sample_recipe(&app, &cookie, "Lentejas estofadas").await;

    // CreateCollectionFn
    let create_payload = serde_json::json!({
        "req": CreateCollectionRequest {
            name: "Cuchara".to_string(),
            description: "Platos calientes".to_string(),
            is_public: false,
        }
    })
    .to_string();
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(CreateCollectionFn::PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(create_payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let created: Collection = serde_json::from_slice(
        &resp.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();

    // AddRecipeToCollectionFn
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(AddRecipeToCollectionFn::PATH)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "collection_id={}&recipe_id={}",
                    created.id, recipe.id
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // ListCollectionsFn populates recipe_ids
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(ListCollectionsFn::PATH)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let list: Vec<Collection> = serde_json::from_slice(
        &resp.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].recipe_ids, vec![recipe.id.clone()]);

    // GetCollectionDetailFn returns recipes and is_owner = true
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(GetCollectionDetailFn::PATH)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("id={}", created.id)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let detail: CollectionDetail = serde_json::from_slice(
        &resp.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert!(detail.is_owner);
    assert_eq!(detail.recipes.len(), 1);
    assert_eq!(detail.recipes[0].title, "Lentejas estofadas");

    // Non-owner cannot read private collection via GetCollectionDetailFn
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(GetCollectionDetailFn::PATH)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie_other)
                .body(Body::from(format!("id={}", created.id)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_ne!(resp.status(), StatusCode::OK);

    // SSR /collections includes link to /collections/{id} and recipe count
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/collections")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let html = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains(&format!("/collections/{}", created.id)));
    assert!(html.contains("1 receta"));

    // SSR /collections/{id} renders collection title and member recipe title
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/collections/{}", created.id))
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let detail_html = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(detail_html.contains("Cuchara"));
    assert!(detail_html.contains("Lentejas estofadas"));

    // UpdateCollectionFn -> make public
    let update_payload = serde_json::json!({
        "id": created.id,
        "req": UpdateCollectionRequest {
            name: "Cuchara y puchero".to_string(),
            description: "De invierno".to_string(),
            is_public: true,
        }
    })
    .to_string();
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(UpdateCollectionFn::PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(update_payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let updated: Collection = serde_json::from_slice(
        &resp.into_body().collect().await.unwrap().to_bytes(),
    )
    .unwrap();
    assert_eq!(updated.name, "Cuchara y puchero");
    assert!(updated.is_public);

    // Public collection is readable without auth cookie
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/collections/{}", created.id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let public_html = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(public_html.contains("Cuchara y puchero"));
    assert!(public_html.contains("Lentejas estofadas"));

    // RemoveRecipeFromCollectionFn
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(RemoveRecipeFromCollectionFn::PATH)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    "collection_id={}&recipe_id={}",
                    created.id, recipe.id
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // DeleteCollectionFn
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(DeleteCollectionFn::PATH)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!("id={}", created.id)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let _ = std::fs::remove_dir_all(&temp_dir);
}
