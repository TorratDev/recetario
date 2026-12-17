use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use recetario_core::ApiErrorBody;
use recetario_server::{AppState, build_router, db, default_leptos_options};
use std::path::PathBuf;
use tower::ServiceExt;

async fn test_app() -> axum::Router {
    let pool = db::create_pool("sqlite::memory:")
        .await
        .expect("in-memory sqlite pool");
    let state = AppState::new(
        pool,
        "test-secret".to_string(),
        default_leptos_options(),
        PathBuf::from("./uploads"),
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

#[tokio::test]
async fn api_register_and_login_flow() {
    let app = test_app().await;

    // Invalid register -> 400 with Spanish validation details
    let bad_reg = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"email":"bad","username":"ab","password":"123"}"#,
        ))
        .unwrap();
    let resp = app.clone().oneshot(bad_reg).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let err: ApiErrorBody = serde_json::from_slice(&body).unwrap();
    assert!(err
        .details
        .iter()
        .any(|d| d.contains("Introduce un correo electrónico válido")));

    // Valid register -> 201 + Set-Cookie
    let reg_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"email":"chef@example.com","username":"chef_uno","password":"password123"}"#,
        ))
        .unwrap();
    let resp = app.clone().oneshot(reg_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    assert!(extract_auth_cookie(resp.headers()).is_some());

    // Duplicate register -> 409 + Spanish message
    let dup_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"email":"chef@example.com","username":"otro","password":"password123"}"#,
        ))
        .unwrap();
    let resp = app.clone().oneshot(dup_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let err: ApiErrorBody = serde_json::from_slice(&body).unwrap();
    assert!(err.message.contains("ya están registrados"));

    // Login with username -> 200 + Set-Cookie
    let login_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"email":"chef_uno","password":"password123"}"#,
        ))
        .unwrap();
    let resp = app.clone().oneshot(login_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(extract_auth_cookie(resp.headers()).is_some());

    // Login with bad password -> 401 + Spanish message
    let bad_login = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"email":"chef@example.com","password":"wrong"}"#,
        ))
        .unwrap();
    let resp = app.oneshot(bad_login).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let err: ApiErrorBody = serde_json::from_slice(&body).unwrap();
    assert_eq!(err.message, "Credenciales inválidas");
}

#[tokio::test]
async fn html_register_form_auto_login_and_redirect() {
    let app = test_app().await;

    let form_req = Request::builder()
        .method("POST")
        .uri("/register")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "email=nueva%40example.com&username=nueva_chef&password=password123&next=%2Fcollections",
        ))
        .unwrap();
    let resp = app.clone().oneshot(form_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        resp.headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/collections")
    );
    let cookie = extract_auth_cookie(resp.headers()).expect("auth_token cookie set on register");

    // Protected route accepts the auto-login cookie
    let protected_req = Request::builder()
        .method("GET")
        .uri("/recipes/new")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(protected_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Guest route redirects authenticated user to /recipes
    let guest_req = Request::builder()
        .method("GET")
        .uri("/login")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(guest_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        resp.headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/recipes")
    );
}

#[tokio::test]
async fn html_register_form_error_feedback() {
    let app = test_app().await;

    let bad_req = Request::builder()
        .method("POST")
        .uri("/register")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "email=ana%40example.com&username=ana_chef&password=123",
        ))
        .unwrap();
    let resp = app.clone().oneshot(bad_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let location = resp
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .expect("redirect location")
        .to_string();
    assert!(location.starts_with("/register?error="));

    let page_req = Request::builder()
        .method("GET")
        .uri(&location)
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(page_req).await.unwrap();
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
    assert!(html.contains("class=\"auth-alert\""));
    assert!(html.contains("al menos 8 caracteres"));
}

#[tokio::test]
async fn html_login_form_error_feedback_and_success() {
    let app = test_app().await;

    // Seed a user
    let reg_req = Request::builder()
        .method("POST")
        .uri("/register")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "email=luis%40example.com&username=luis_chef&password=password123",
        ))
        .unwrap();
    let resp = app.clone().oneshot(reg_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);

    // Wrong password -> 303 to /login?error=... -> GET renders alert
    let bad_login = Request::builder()
        .method("POST")
        .uri("/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("email=luis_chef&password=wrong"))
        .unwrap();
    let resp = app.clone().oneshot(bad_login).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    let location = resp
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .expect("redirect location")
        .to_string();
    assert!(location.starts_with("/login?error="));

    let page_req = Request::builder()
        .method("GET")
        .uri(&location)
        .body(Body::empty())
        .unwrap();
    let resp = app.clone().oneshot(page_req).await.unwrap();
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
    assert!(html.contains("class=\"auth-alert\""));
    assert!(html.contains("Credenciales inv"));

    // Valid login with unsafe external next -> falls back to /recipes
    let ok_login = Request::builder()
        .method("POST")
        .uri("/login")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "email=luis_chef&password=password123&next=https%3A%2F%2Fevil.example",
        ))
        .unwrap();
    let resp = app.oneshot(ok_login).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        resp.headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/recipes")
    );
    assert!(extract_auth_cookie(resp.headers()).is_some());
}

#[tokio::test]
async fn html_logout_clears_cookie_and_redirects() {
    let app = test_app().await;

    let logout_req = Request::builder()
        .method("POST")
        .uri("/logout")
        .header(header::COOKIE, "auth_token=some-token")
        .body(Body::empty())
        .unwrap();
    let resp = app.oneshot(logout_req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        resp.headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/")
    );
    let set_cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .expect("Set-Cookie header");
    assert!(set_cookie.contains("auth_token="));
    assert!(set_cookie.contains("Max-Age=0"));
}
