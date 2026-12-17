use leptos::prelude::*;
use leptos_router::{components::A, hooks::use_query_map};

use crate::{CurrentUserResource, encode_query_component};

const DEFAULT_AUTH_REDIRECT: &str = "/recipes";

fn sanitize_next(raw: Option<String>) -> (String, bool) {
    match raw.as_deref().map(str::trim) {
        Some(path) if path.starts_with('/') && !path.starts_with("//") => {
            (path.to_string(), true)
        }
        _ => (DEFAULT_AUTH_REDIRECT.to_string(), false),
    }
}

#[cfg(target_arch = "wasm32")]
fn format_api_error(err: recetario_core::ApiErrorBody) -> String {
    if err.details.is_empty() {
        err.message
    } else {
        err.details.join(" · ")
    }
}

#[component]
pub fn LoginPage() -> AnyView {
    let query = use_query_map();
    let initial_query = query.get_untracked();
    let initial_error = initial_query
        .get("error")
        .filter(|s| !s.trim().is_empty());
    let initial_email = initial_query.get("email").unwrap_or_default();
    let (next_target, has_custom_next) = sanitize_next(initial_query.get("next"));

    let (_email, set_email) = signal(initial_email.clone());
    let (_password, set_password) = signal(String::new());
    let (submitting, _set_submitting) = signal(false);
    let (error_msg, set_error_msg) = signal(initial_error);

    let email_ref = NodeRef::<leptos::html::Input>::new();
    let password_ref = NodeRef::<leptos::html::Input>::new();

    let current_user = expect_context::<CurrentUserResource>().0;
    let guard_dest = next_target.clone();
    Effect::new(move |_| {
        if let Some(Ok(Some(_))) = current_user.get() {
            #[cfg(target_arch = "wasm32")]
            if let Some(win) = web_sys::window() {
                let _ = win.location().set_href(&guard_dest);
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = &guard_dest;
        }
    });

    let submit_dest = next_target.clone();
    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if submitting.get_untracked() {
            return;
        }
        set_error_msg.set(None);

        #[cfg(target_arch = "wasm32")]
        {
            use gloo_net::http::Request;
            use recetario_core::{ApiErrorBody, LoginRequest};

            let email_val = email_ref
                .get()
                .map(|el| el.value())
                .unwrap_or_else(|| _email.get_untracked());
            let password_val = password_ref
                .get()
                .map(|el| el.value())
                .unwrap_or_else(|| _password.get_untracked());

            _set_submitting.set(true);
            let dest = submit_dest.clone();
            let payload = LoginRequest {
                email: email_val,
                password: password_val,
            };
            wasm_bindgen_futures::spawn_local(async move {
                let resp = Request::post("/api/v1/auth/login")
                    .json(&payload)
                    .expect("valid json")
                    .send()
                    .await;
                match resp {
                    Ok(r) if r.ok() => {
                        if let Some(win) = web_sys::window() {
                            let _ = win.location().set_href(&dest);
                        }
                    }
                    Ok(r) => {
                        let msg = match r.json::<ApiErrorBody>().await {
                            Ok(err) => format_api_error(err),
                            Err(_) => "Credenciales inválidas".to_string(),
                        };
                        set_error_msg.set(Some(msg));
                        _set_submitting.set(false);
                    }
                    Err(e) => {
                        set_error_msg.set(Some(format!("Error de conexión: {e}")));
                        _set_submitting.set(false);
                    }
                }
            });
        }

        #[cfg(not(target_arch = "wasm32"))]
        let _ = &submit_dest;
    };

    let register_href = if has_custom_next {
        format!("/register?next={}", encode_query_component(&next_target))
    } else {
        "/register".to_string()
    };

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="auth-sheet">
                    <h1 style="font-size:var(--text-heading); margin-bottom:1.5rem;">"Iniciar sesión"</h1>
                    <form method="post" action="/login" on:submit=on_submit>
                        <input type="hidden" name="next" value=next_target/>
                        <div class="field">
                            <label for="login-email">"Correo electrónico o usuario"</label>
                            <input
                                id="login-email"
                                name="email"
                                type="text"
                                autocomplete="username"
                                placeholder="tu@correo.com o usuario"
                                required
                                node_ref=email_ref
                                value=initial_email
                                on:input=move |ev| set_email.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="login-password">"Contraseña"</label>
                            <input
                                id="login-password"
                                name="password"
                                type="password"
                                autocomplete="current-password"
                                required
                                node_ref=password_ref
                                on:input=move |ev| set_password.set(event_target_value(&ev))
                            />
                        </div>
                        {move || error_msg.get().map(|err| view! { <div class="auth-alert" role="alert">{err}</div> })}
                        <div class="row-actions" style="margin-top:1.25rem; justify-content:space-between;">
                            <button type="submit" class="btn" prop:disabled=move || submitting.get()>
                                {move || if submitting.get() { "Entrando..." } else { "Entrar" }}
                            </button>
                            <A href=register_href attr:class="text-link">"Crear una cuenta"</A>
                        </div>
                    </form>
                </div>
            </div>
        </div>
    }
    .into_any()
}

#[component]
pub fn RegisterPage() -> AnyView {
    let query = use_query_map();
    let initial_query = query.get_untracked();
    let initial_error = initial_query
        .get("error")
        .filter(|s| !s.trim().is_empty());
    let initial_email = initial_query.get("email").unwrap_or_default();
    let initial_username = initial_query.get("username").unwrap_or_default();
    let (next_target, has_custom_next) = sanitize_next(initial_query.get("next"));

    let (_email, set_email) = signal(initial_email.clone());
    let (_username, set_username) = signal(initial_username.clone());
    let (_password, set_password) = signal(String::new());
    let (submitting, _set_submitting) = signal(false);
    let (error_msg, set_error_msg) = signal(initial_error);

    let email_ref = NodeRef::<leptos::html::Input>::new();
    let username_ref = NodeRef::<leptos::html::Input>::new();
    let password_ref = NodeRef::<leptos::html::Input>::new();

    let current_user = expect_context::<CurrentUserResource>().0;
    let guard_dest = next_target.clone();
    Effect::new(move |_| {
        if let Some(Ok(Some(_))) = current_user.get() {
            #[cfg(target_arch = "wasm32")]
            if let Some(win) = web_sys::window() {
                let _ = win.location().set_href(&guard_dest);
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = &guard_dest;
        }
    });

    let submit_dest = next_target.clone();
    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if submitting.get_untracked() {
            return;
        }
        set_error_msg.set(None);

        #[cfg(target_arch = "wasm32")]
        {
            use gloo_net::http::Request;
            use recetario_core::{ApiErrorBody, RegisterRequest};

            let email_val = email_ref
                .get()
                .map(|el| el.value())
                .unwrap_or_else(|| _email.get_untracked());
            let username_val = username_ref
                .get()
                .map(|el| el.value())
                .unwrap_or_else(|| _username.get_untracked());
            let password_val = password_ref
                .get()
                .map(|el| el.value())
                .unwrap_or_else(|| _password.get_untracked());

            _set_submitting.set(true);
            let dest = submit_dest.clone();
            let payload = RegisterRequest {
                email: email_val,
                username: username_val,
                password: password_val,
                first_name: String::new(),
                last_name: String::new(),
            };
            wasm_bindgen_futures::spawn_local(async move {
                let resp = Request::post("/api/v1/auth/register")
                    .json(&payload)
                    .expect("valid json")
                    .send()
                    .await;
                match resp {
                    Ok(r) if r.ok() => {
                        if let Some(win) = web_sys::window() {
                            let _ = win.location().set_href(&dest);
                        }
                    }
                    Ok(r) => {
                        let msg = match r.json::<ApiErrorBody>().await {
                            Ok(err) => format_api_error(err),
                            Err(_) => "No se pudo completar el registro".to_string(),
                        };
                        set_error_msg.set(Some(msg));
                        _set_submitting.set(false);
                    }
                    Err(e) => {
                        set_error_msg.set(Some(format!("Error de conexión: {e}")));
                        _set_submitting.set(false);
                    }
                }
            });
        }

        #[cfg(not(target_arch = "wasm32"))]
        let _ = &submit_dest;
    };

    let login_href = if has_custom_next {
        format!("/login?next={}", encode_query_component(&next_target))
    } else {
        "/login".to_string()
    };

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="auth-sheet">
                    <h1 style="font-size:var(--text-heading); margin-bottom:0.5rem;">"Crear cuenta"</h1>
                    <p class="muted prose" style="margin:0 0 1.5rem;">
                        "El primer usuario registrado en el servidor será administrador del hogar."
                    </p>
                    <form method="post" action="/register" on:submit=on_submit>
                        <input type="hidden" name="next" value=next_target/>
                        <div class="field">
                            <label for="reg-email">"Correo electrónico"</label>
                            <input
                                id="reg-email"
                                name="email"
                                type="email"
                                autocomplete="email"
                                required
                                node_ref=email_ref
                                value=initial_email
                                on:input=move |ev| set_email.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="reg-username">"Nombre de usuario"</label>
                            <input
                                id="reg-username"
                                name="username"
                                type="text"
                                autocomplete="username"
                                required
                                node_ref=username_ref
                                value=initial_username
                                on:input=move |ev| set_username.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="reg-password">"Contraseña (mínimo 8 caracteres)"</label>
                            <input
                                id="reg-password"
                                name="password"
                                type="password"
                                autocomplete="new-password"
                                required
                                minlength="8"
                                node_ref=password_ref
                                on:input=move |ev| set_password.set(event_target_value(&ev))
                            />
                        </div>
                        {move || error_msg.get().map(|err| view! { <div class="auth-alert" role="alert">{err}</div> })}
                        <div class="row-actions" style="margin-top:1.25rem; justify-content:space-between;">
                            <button type="submit" class="btn" prop:disabled=move || submitting.get()>
                                {move || if submitting.get() { "Creando cuenta..." } else { "Registrarse" }}
                            </button>
                            <A href=login_href attr:class="text-link">"¿Ya tienes cuenta?"</A>
                        </div>
                    </form>
                </div>
            </div>
        </div>
    }
    .into_any()
}
