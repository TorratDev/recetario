use leptos::prelude::*;
use leptos_router::components::A;

#[cfg(target_arch = "wasm32")]
fn decode_percent(raw: &str) -> String {
    let mut bytes = Vec::with_capacity(raw.len());
    let raw_bytes = raw.as_bytes();
    let mut i = 0;
    while i < raw_bytes.len() {
        if raw_bytes[i] == b'%'
            && i + 2 < raw_bytes.len()
            && let Ok(val) = u8::from_str_radix(&raw[i + 1..i + 3], 16)
        {
            bytes.push(val);
            i += 3;
            continue;
        }
        if raw_bytes[i] == b'+' {
            bytes.push(b' ');
        } else {
            bytes.push(raw_bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(target_arch = "wasm32")]
fn next_redirect_target() -> String {
    let search = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    let query = search.strip_prefix('?').unwrap_or(&search);
    for pair in query.split('&') {
        if let Some(val) = pair.strip_prefix("next=") {
            let decoded = decode_percent(val);
            if decoded.starts_with('/') && !decoded.starts_with("//") {
                return decoded;
            }
        }
    }
    "/recipes".to_string()
}

#[component]
pub fn LoginPage() -> AnyView {
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (submitting, _set_submitting) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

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

            _set_submitting.set(true);
            let payload = LoginRequest {
                email: email.get(),
                password: password.get(),
            };
            wasm_bindgen_futures::spawn_local(async move {
                let resp = Request::post("/api/v1/auth/login")
                    .json(&payload)
                    .expect("valid json")
                    .send()
                    .await;
                match resp {
                    Ok(r) if r.ok() => {
                        let dest = next_redirect_target();
                        if let Some(win) = web_sys::window() {
                            let _ = win.location().set_href(&dest);
                        }
                    }
                    Ok(r) => {
                        let msg = match r.json::<ApiErrorBody>().await {
                            Ok(err) => err.message,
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
    };

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="auth-sheet">
                    <h1 style="font-size:var(--text-heading); margin-bottom:1.5rem;">"Iniciar sesión"</h1>
                    <form on:submit=on_submit>
                        <div class="field">
                            <label for="login-email">"Correo electrónico o usuario"</label>
                            <input
                                id="login-email"
                                type="text"
                                autocomplete="username"
                                placeholder="tu@correo.com o usuario"
                                required
                                prop:value=email
                                on:input=move |ev| set_email.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="login-password">"Contraseña"</label>
                            <input
                                id="login-password"
                                type="password"
                                autocomplete="current-password"
                                required
                                prop:value=password
                                on:input=move |ev| set_password.set(event_target_value(&ev))
                            />
                        </div>
                        {move || error_msg.get().map(|err| view! { <p class="error-text" role="alert">{err}</p> })}
                        <div class="row-actions" style="margin-top:1.25rem; justify-content:space-between;">
                            <button type="submit" class="btn" prop:disabled=move || submitting.get()>
                                {move || if submitting.get() { "Entrando..." } else { "Entrar" }}
                            </button>
                            <A href="/register" attr:class="text-link">"Crear una cuenta"</A>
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
    let (email, set_email) = signal(String::new());
    let (username, set_username) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (submitting, _set_submitting) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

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

            _set_submitting.set(true);
            let payload = RegisterRequest {
                email: email.get(),
                username: username.get(),
                password: password.get(),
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
                            let _ = win.location().set_href("/recipes");
                        }
                    }
                    Ok(r) => {
                        let msg = match r.json::<ApiErrorBody>().await {
                            Ok(err) => {
                                if err.details.is_empty() {
                                    err.message
                                } else {
                                    err.details.join(" · ")
                                }
                            }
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
    };

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="auth-sheet">
                    <h1 style="font-size:var(--text-heading); margin-bottom:0.5rem;">"Crear cuenta"</h1>
                    <p class="muted prose" style="margin:0 0 1.5rem;">
                        "El primer usuario registrado en el servidor será administrador del hogar."
                    </p>
                    <form on:submit=on_submit>
                        <div class="field">
                            <label for="reg-email">"Correo electrónico"</label>
                            <input
                                id="reg-email"
                                type="email"
                                autocomplete="email"
                                required
                                prop:value=email
                                on:input=move |ev| set_email.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="reg-username">"Nombre de usuario"</label>
                            <input
                                id="reg-username"
                                type="text"
                                autocomplete="username"
                                required
                                prop:value=username
                                on:input=move |ev| set_username.set(event_target_value(&ev))
                            />
                        </div>
                        <div class="field">
                            <label for="reg-password">"Contraseña (mínimo 8 caracteres)"</label>
                            <input
                                id="reg-password"
                                type="password"
                                autocomplete="new-password"
                                required
                                minlength="8"
                                prop:value=password
                                on:input=move |ev| set_password.set(event_target_value(&ev))
                            />
                        </div>
                        {move || error_msg.get().map(|err| view! { <p class="error-text" role="alert">{err}</p> })}
                        <div class="row-actions" style="margin-top:1.25rem; justify-content:space-between;">
                            <button type="submit" class="btn" prop:disabled=move || submitting.get()>
                                {move || if submitting.get() { "Creando cuenta..." } else { "Registrarse" }}
                            </button>
                            <A href="/login" attr:class="text-link">"¿Ya tienes cuenta?"</A>
                        </div>
                    </form>
                </div>
            </div>
        </div>
    }
    .into_any()
}
