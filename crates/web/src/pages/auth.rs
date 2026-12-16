use leptos::prelude::*;
use leptos_router::components::A;

#[component]
pub fn LoginPage() -> impl IntoView {
    let (email, set_email) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_error_msg.set(None);

        #[cfg(target_arch = "wasm32")]
        {
            use gloo_net::http::Request;
            use recetario_core::{ApiErrorBody, LoginRequest};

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
                        if let Some(win) = web_sys::window() {
                            let _ = win.location().set_href("/recipes");
                        }
                    }
                    Ok(r) => {
                        let msg = match r.json::<ApiErrorBody>().await {
                            Ok(err) => err.message,
                            Err(_) => "Credenciales inválidas".to_string(),
                        };
                        set_error_msg.set(Some(msg));
                    }
                    Err(e) => set_error_msg.set(Some(format!("Error de conexión: {e}"))),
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
                            <label for="login-email">"Correo electrónico"</label>
                            <input
                                id="login-email"
                                type="email"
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
                                required
                                prop:value=password
                                on:input=move |ev| set_password.set(event_target_value(&ev))
                            />
                        </div>
                        {move || error_msg.get().map(|err| view! { <p class="error-text">{err}</p> })}
                        <div class="row-actions" style="margin-top:1.25rem; justify-content:space-between;">
                            <button type="submit" class="btn">"Entrar"</button>
                            <A href="/register" attr:class="text-link">"Crear una cuenta"</A>
                        </div>
                    </form>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn RegisterPage() -> impl IntoView {
    let (email, set_email) = signal(String::new());
    let (username, set_username) = signal(String::new());
    let (password, set_password) = signal(String::new());
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

    let on_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        set_error_msg.set(None);

        #[cfg(target_arch = "wasm32")]
        {
            use gloo_net::http::Request;
            use recetario_core::{ApiErrorBody, RegisterRequest};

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
                    }
                    Err(e) => set_error_msg.set(Some(format!("Error de conexión: {e}"))),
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
                                required
                                minlength="8"
                                prop:value=password
                                on:input=move |ev| set_password.set(event_target_value(&ev))
                            />
                        </div>
                        {move || error_msg.get().map(|err| view! { <p class="error-text">{err}</p> })}
                        <div class="row-actions" style="margin-top:1.25rem; justify-content:space-between;">
                            <button type="submit" class="btn">"Registrarse"</button>
                            <A href="/login" attr:class="text-link">"¿Ya tienes cuenta?"</A>
                        </div>
                    </form>
                </div>
            </div>
        </div>
    }
}
