use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use image::{ImageFormat, Rgba, RgbaImage};
use leptos::server_fn::ServerFn;
use recetario_core::{
    AddRecipeToShoppingListRequest, BatchCreateRecipesRequest, BatchCreateRecipesResponse,
    CreateRecipeRequest, Difficulty, NewIngredient, NewInstruction, Paginated, RecipeDetail,
    RecipeSummary, ShoppingListItem, UploadInfo,
};
use recetario_server::{AppState, build_router, db, default_leptos_options};
use recetario_web::server_fns::{CreateRecipeFn, ListRecipesFn};
use std::io::Cursor;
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

async fn register_and_get_cookie(app: &axum::Router) -> String {
    let reg_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"email":"chef@example.com","username":"chef_test","password":"password123"}"#,
        ))
        .unwrap();
    let resp = app.clone().oneshot(reg_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    extract_auth_cookie(resp.headers()).expect("auth_token cookie")
}

#[tokio::test]
async fn server_fn_create_recipe_json_and_list_recipes() {
    let temp_dir = std::env::temp_dir().join(format!("recetario-test-{}", Uuid::new_v4()));
    let app = test_app(temp_dir.clone()).await;
    let cookie = register_and_get_cookie(&app).await;

    let req_payload = CreateRecipeRequest {
        title: "Tortilla de patatas casera".to_string(),
        description: "Jugosa y dorada por fuera.".to_string(),
        prep_time: 15,
        cook_time: 20,
        servings: 4,
        difficulty: Difficulty::Medium,
        category: "Huevos".to_string(),
        cuisine: "Española".to_string(),
        image_url: Some("/uploads/test-cover-id".to_string()),
        source_scan_upload_id: None,
        ingredients: vec![
            NewIngredient {
                name: "Patatas".to_string(),
                quantity: Some(500.0),
                unit: "g".to_string(),
                amount_text: "500 g".to_string(),
                notes: None,
            },
            NewIngredient {
                name: "Huevos".to_string(),
                quantity: Some(4.0),
                unit: "uds".to_string(),
                amount_text: "4 uds".to_string(),
                notes: None,
            },
        ],
        instructions: vec![
            NewInstruction {
                text: "Pochar las patatas lentamente.".to_string(),
                duration_minutes: Some(15),
                temperature: None,
            },
            NewInstruction {
                text: "Cuajar con el huevo batido.".to_string(),
                duration_minutes: Some(5),
                temperature: None,
            },
        ],
        tags: vec!["casera".to_string(), "cena".to_string()],
    };

    let body_json = serde_json::json!({ "req": req_payload }).to_string();
    let create_req = Request::builder()
        .method("POST")
        .uri(CreateRecipeFn::PATH)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .body(Body::from(body_json))
        .unwrap();
    let resp = app.clone().oneshot(create_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let created: RecipeDetail = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(created.title, "Tortilla de patatas casera");
    assert_eq!(created.ingredients.len(), 2);
    assert_eq!(created.instructions.len(), 2);
    assert_eq!(created.image_url.as_deref(), Some("/uploads/test-cover-id"));

    // Verify SSR /recipes includes the created recipe
    let list_page_req = Request::builder()
        .method("GET")
        .uri("/recipes")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(list_page_req).await.unwrap();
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
    assert!(html.contains("Tortilla de patatas casera"));

    // Verify SSR /recipes/{id} includes title, ingredients, instructions, and image_url
    let detail_req = Request::builder()
        .method("GET")
        .uri(format!("/recipes/{}", created.id))
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(detail_req).await.unwrap();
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
    assert!(detail_html.contains("Tortilla de patatas casera"));
    assert!(detail_html.contains("Patatas"));
    assert!(detail_html.contains("Pochar las patatas lentamente."));
    assert!(detail_html.contains("/uploads/test-cover-id"));

    // Verify ListRecipesFn server function returns the created recipe
    let fn_list_req = Request::builder()
        .method("POST")
        .uri(ListRecipesFn::PATH)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(fn_list_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let list_bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let summaries: Vec<RecipeSummary> = serde_json::from_slice(&list_bytes).unwrap();
    assert!(summaries.iter().any(|r| r.id == created.id && r.title == "Tortilla de patatas casera"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn upload_image_endpoint_returns_upload_info_and_serves_file() {
    let temp_dir = std::env::temp_dir().join(format!("recetario-upload-{}", Uuid::new_v4()));
    let app = test_app(temp_dir.clone()).await;
    let cookie = register_and_get_cookie(&app).await;

    let mut img = RgbaImage::new(2, 2);
    img.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
    let mut png_bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .unwrap();

    let boundary = "----recetarioTestBoundary7MA4YWxkTrZu0gW";
    let mut multipart_body = Vec::new();
    multipart_body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"dish.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    multipart_body.extend_from_slice(&png_bytes);
    multipart_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let upload_req = Request::builder()
        .method("POST")
        .uri("/api/v1/uploads")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .header(header::COOKIE, &cookie)
        .body(Body::from(multipart_body))
        .unwrap();
    let resp = app.clone().oneshot(upload_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let upload_bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let info: UploadInfo = serde_json::from_slice(&upload_bytes).unwrap();
    assert_eq!(info.content_type, "image/webp");
    assert!(info.url.starts_with("/uploads/"));

    let serve_req = Request::builder()
        .method("GET")
        .uri(&info.url)
        .body(Body::empty())
        .unwrap();
    let serve_resp = app.oneshot(serve_req).await.unwrap();
    assert_eq!(serve_resp.status(), StatusCode::OK);
    assert_eq!(
        serve_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("image/webp")
    );

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn batch_create_recipes_creates_all_atomically_and_rejects_invalid_batches() {
    let temp_dir = std::env::temp_dir().join(format!("recetario-batch-{}", Uuid::new_v4()));
    let app = test_app(temp_dir.clone()).await;
    let cookie = register_and_get_cookie(&app).await;

    // Empty batch -> 422
    let empty_req = Request::builder()
        .method("POST")
        .uri("/api/v1/recipes/batch")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .body(Body::from(
            serde_json::to_string(&BatchCreateRecipesRequest { recipes: vec![] }).unwrap(),
        ))
        .unwrap();
    let empty_resp = app.clone().oneshot(empty_req).await.unwrap();
    assert_eq!(empty_resp.status(), StatusCode::BAD_REQUEST);

    // Partially invalid batch -> 422 and zero recipes persisted
    let invalid_batch = BatchCreateRecipesRequest {
        recipes: vec![
            CreateRecipeRequest {
                title: "Receta válida".to_string(),
                description: String::new(),
                prep_time: 5,
                cook_time: 10,
                servings: 2,
                difficulty: Difficulty::Easy,
                category: String::new(),
                cuisine: String::new(),
                image_url: None,
                source_scan_upload_id: None,
                ingredients: vec![],
                instructions: vec![],
                tags: vec![],
            },
            CreateRecipeRequest {
                title: "   ".to_string(),
                description: String::new(),
                prep_time: 0,
                cook_time: 0,
                servings: 1,
                difficulty: Difficulty::Easy,
                category: String::new(),
                cuisine: String::new(),
                image_url: None,
                source_scan_upload_id: None,
                ingredients: vec![],
                instructions: vec![],
                tags: vec![],
            },
        ],
    };
    let invalid_req = Request::builder()
        .method("POST")
        .uri("/api/v1/recipes/batch")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .body(Body::from(serde_json::to_string(&invalid_batch).unwrap()))
        .unwrap();
    let invalid_resp = app.clone().oneshot(invalid_req).await.unwrap();
    assert_eq!(invalid_resp.status(), StatusCode::BAD_REQUEST);

    let list_req = Request::builder()
        .method("GET")
        .uri("/api/v1/recipes")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let list_resp = app.clone().oneshot(list_req).await.unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_bytes = list_resp.into_body().collect().await.unwrap().to_bytes();
    let page: Paginated<RecipeSummary> = serde_json::from_slice(&list_bytes).unwrap();
    assert_eq!(page.total, 0);

    // Valid batch of 2 recipes -> 201 and both persisted
    let valid_batch = BatchCreateRecipesRequest {
        recipes: vec![
            CreateRecipeRequest {
                title: "Gazpacho andaluz".to_string(),
                description: "Frío y refrescante".to_string(),
                prep_time: 15,
                cook_time: 0,
                servings: 4,
                difficulty: Difficulty::Easy,
                category: "Sopas".to_string(),
                cuisine: "Española".to_string(),
                image_url: None,
                source_scan_upload_id: None,
                ingredients: vec![NewIngredient {
                    name: "Tomate".to_string(),
                    quantity: Some(1.0),
                    unit: "kg".to_string(),
                    amount_text: "1 kg".to_string(),
                    notes: None,
                }],
                instructions: vec![NewInstruction {
                    text: "Triturar todo.".to_string(),
                    duration_minutes: None,
                    temperature: None,
                }],
                tags: vec!["verano".to_string()],
            },
            CreateRecipeRequest {
                title: "Salmorejo cordobés".to_string(),
                description: "Cremoso".to_string(),
                prep_time: 15,
                cook_time: 0,
                servings: 4,
                difficulty: Difficulty::Easy,
                category: "Sopas".to_string(),
                cuisine: "Española".to_string(),
                image_url: None,
                source_scan_upload_id: None,
                ingredients: vec![NewIngredient {
                    name: "Pan".to_string(),
                    quantity: Some(200.0),
                    unit: "g".to_string(),
                    amount_text: "200 g".to_string(),
                    notes: None,
                }],
                instructions: vec![NewInstruction {
                    text: "Emulsionar con aceite.".to_string(),
                    duration_minutes: None,
                    temperature: None,
                }],
                tags: vec!["verano".to_string()],
            },
        ],
    };
    let batch_req = Request::builder()
        .method("POST")
        .uri("/api/v1/recipes/batch")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .body(Body::from(serde_json::to_string(&valid_batch).unwrap()))
        .unwrap();
    let batch_resp = app.clone().oneshot(batch_req).await.unwrap();
    assert_eq!(batch_resp.status(), StatusCode::CREATED);
    let batch_bytes = batch_resp.into_body().collect().await.unwrap().to_bytes();
    let created: BatchCreateRecipesResponse = serde_json::from_slice(&batch_bytes).unwrap();
    assert_eq!(created.recipes.len(), 2);
    assert_eq!(created.recipes[0].title, "Gazpacho andaluz");
    assert_eq!(created.recipes[1].title, "Salmorejo cordobés");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn shopping_list_from_recipe_adds_selected_names_without_quantities_and_deduplicates() {
    let temp_dir = std::env::temp_dir().join(format!("recetario-test-{}", Uuid::new_v4()));
    let app = test_app(temp_dir.clone()).await;
    let cookie = register_and_get_cookie(&app).await;

    let create_req = CreateRecipeRequest {
        title: "Tortilla".to_string(),
        description: String::new(),
        prep_time: 10,
        cook_time: 15,
        servings: 4,
        difficulty: Difficulty::Easy,
        category: "Principal".to_string(),
        cuisine: "Española".to_string(),
        image_url: None,
        source_scan_upload_id: None,
        ingredients: vec![
            NewIngredient {
                name: "Huevos".to_string(),
                quantity: Some(4.0),
                unit: "ud".to_string(),
                amount_text: "4 ud".to_string(),
                notes: None,
            },
            NewIngredient {
                name: "Sal".to_string(),
                quantity: Some(1.0),
                unit: "pizca".to_string(),
                amount_text: "1 pizca".to_string(),
                notes: None,
            },
            NewIngredient {
                name: "Patatas".to_string(),
                quantity: Some(500.0),
                unit: "g".to_string(),
                amount_text: "500 g".to_string(),
                notes: None,
            },
        ],
        instructions: vec![],
        tags: vec![],
    };

    let recipe_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/recipes")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(serde_json::to_vec(&create_req).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(recipe_resp.status(), StatusCode::CREATED);
    let recipe_bytes = recipe_resp.into_body().collect().await.unwrap().to_bytes();
    let recipe: RecipeDetail = serde_json::from_slice(&recipe_bytes).unwrap();

    let first_req = AddRecipeToShoppingListRequest {
        recipe_id: recipe.id.clone(),
        target_servings: None,
        ingredient_names: Some(vec!["Huevos".to_string(), "Patatas".to_string()]),
    };
    let first_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/shopping-list/from-recipe")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(serde_json::to_vec(&first_req).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first_resp.status(), StatusCode::CREATED);
    let first_bytes = first_resp.into_body().collect().await.unwrap().to_bytes();
    let first_items: Vec<ShoppingListItem> = serde_json::from_slice(&first_bytes).unwrap();
    assert_eq!(first_items.len(), 2);
    assert_eq!(first_items[0].name, "Huevos");
    assert_eq!(first_items[1].name, "Patatas");
    for item in &first_items {
        assert_eq!(item.quantity, None);
        assert_eq!(item.unit, "");
        assert_eq!(item.amount_text, "");
    }

    let second_req = AddRecipeToShoppingListRequest {
        recipe_id: recipe.id,
        target_servings: None,
        ingredient_names: Some(vec![
            "huevos".to_string(),
            "Patatas".to_string(),
            "Cebolla".to_string(),
        ]),
    };
    let second_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/shopping-list/from-recipe")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(serde_json::to_vec(&second_req).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second_resp.status(), StatusCode::CREATED);
    let second_bytes = second_resp.into_body().collect().await.unwrap().to_bytes();
    let second_items: Vec<ShoppingListItem> = serde_json::from_slice(&second_bytes).unwrap();
    assert_eq!(second_items.len(), 1);
    assert_eq!(second_items[0].name, "Cebolla");

    let _ = std::fs::remove_dir_all(&temp_dir);
}
