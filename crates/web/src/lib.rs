pub mod pages;
pub mod server_fns;

use leptos::prelude::*;
use leptos_meta::{MetaTags, Title, provide_meta_context};
use leptos_router::{
    components::{A, Route, Router, Routes},
    path,
};

use pages::{
    auth::{LoginPage, RegisterPage},
    collections::CollectionsPage,
    home::HomePage,
    recipe_detail::RecipeDetailPage,
    recipe_form::RecipeFormPage,
    recipes::RecipesPage,
    shopping_list::ShoppingListPage,
};

const APP_CSS: &str = r#"
:root {
  --bg: #faf8f5;
  --surface: #ffffff;
  --text: #1c1917;
  --muted: #6b7280;
  --accent: #c2410c;
  --accent-hover: #9a3412;
  --border: #e7e5e4;
  --radius: 12px;
}
* { box-sizing: border-box; }
body {
  margin: 0;
  font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif;
  background: var(--bg);
  color: var(--text);
  line-height: 1.5;
}
a { color: inherit; text-decoration: none; }
.container { max-width: 1100px; margin: 0 auto; padding: 0 1.25rem; }
.site-header {
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  position: sticky;
  top: 0;
  z-index: 10;
}
.header-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  min-height: 64px;
  flex-wrap: wrap;
  padding: 0.5rem 0;
}
.brand { font-weight: 800; font-size: 1.25rem; color: var(--accent); letter-spacing: -0.02em; }
.nav-links { display: flex; align-items: center; gap: 1.1rem; font-weight: 500; flex-wrap: wrap; }
.nav-links a:hover { color: var(--accent); }
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.4rem;
  padding: 0.55rem 1.05rem;
  border-radius: 8px;
  border: 1px solid transparent;
  font-weight: 600;
  cursor: pointer;
  background: var(--accent);
  color: #fff;
  font-size: 0.92rem;
}
.btn:hover { background: var(--accent-hover); }
.btn:disabled { opacity: 0.5; cursor: not-allowed; }
.btn-outline {
  background: transparent;
  color: var(--text);
  border-color: var(--border);
}
.btn-outline:hover { background: #f5f5f4; }
.btn-danger { background: #b91c1c; color: #fff; }
.btn-danger:hover { background: #991b1b; }
.main-content { padding: 2rem 0 4rem; min-height: calc(100vh - 130px); }
.hero {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 2.75rem 1.75rem;
  text-align: center;
  margin-bottom: 2rem;
}
.hero h1 { font-size: clamp(1.75rem, 4vw, 2.6rem); margin: 0 0 0.75rem; }
.hero p { color: var(--muted); max-width: 620px; margin: 0 auto 1.5rem; }
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 1.25rem;
}
.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1.25rem;
  display: flex;
  flex-direction: column;
  gap: 0.55rem;
}
.card h3 { margin: 0; font-size: 1.1rem; }
.muted { color: var(--muted); font-size: 0.92rem; }
.error-text { color: #b91c1c; font-size: 0.92rem; font-weight: 500; }
.success-text { color: #15803d; font-size: 0.92rem; font-weight: 500; }
.badge {
  display: inline-block;
  font-size: 0.75rem;
  font-weight: 600;
  padding: 0.2rem 0.6rem;
  border-radius: 999px;
  background: #ffedd5;
  color: #9a3412;
  width: fit-content;
}
.form-card {
  max-width: 680px;
  margin: 0 auto;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1.75rem;
}
.field { display: flex; flex-direction: column; gap: 0.35rem; margin-bottom: 1rem; }
.field label { font-weight: 600; font-size: 0.9rem; }
.field input, .field textarea, .field select {
  padding: 0.6rem 0.8rem;
  border: 1px solid var(--border);
  border-radius: 8px;
  font: inherit;
  background: #fff;
}
.row-actions { display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: center; }
.stepper { display: inline-flex; align-items: center; gap: 0.6rem; border: 1px solid var(--border); border-radius: 8px; padding: 0.2rem 0.5rem; background: var(--surface); }
.cook-mode-card {
  background: #fffbeb;
  border: 2px solid var(--accent);
  border-radius: var(--radius);
  padding: 2rem;
  margin: 1.5rem 0;
}
.ocr-box {
  background: #fff7ed;
  border: 1px dashed var(--accent);
  border-radius: var(--radius);
  padding: 1.25rem;
  margin-bottom: 1.5rem;
}
.check-item {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.65rem 0;
  border-bottom: 1px solid var(--border);
}
.check-item.done span { text-decoration: line-through; color: var(--muted); }
.site-footer {
  border-top: 1px solid var(--border);
  padding: 1.5rem 0;
  color: var(--muted);
  font-size: 0.9rem;
  text-align: center;
}
"#;

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="es">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options=options/>
                <MetaTags/>
                <style>{APP_CSS}</style>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <Title text="Recetario — Cocina del Hogar"/>
        <Router>
            <header class="site-header">
                <div class="container header-inner">
                    <A href="/" attr:class="brand">"Recetario"</A>
                    <nav class="nav-links">
                        <A href="/recipes">"Recetas"</A>
                        <A href="/shopping-list">"Lista de la compra"</A>
                        <A href="/collections">"Colecciones"</A>
                        <A href="/recipes/new">"Nueva receta"</A>
                        <A href="/login" attr:class="btn btn-outline">"Iniciar sesión"</A>
                    </nav>
                </div>
            </header>

            <main class="main-content">
                <div class="container">
                    <Routes fallback=|| view! { <p class="muted">"Página no encontrada."</p> }>
                        <Route path=path!("/") view=HomePage/>
                        <Route path=path!("/recipes") view=RecipesPage/>
                        <Route path=path!("/recipes/new") view=RecipeFormPage/>
                        <Route path=path!("/recipes/:id") view=RecipeDetailPage/>
                        <Route path=path!("/shopping-list") view=ShoppingListPage/>
                        <Route path=path!("/collections") view=CollectionsPage/>
                        <Route path=path!("/login") view=LoginPage/>
                        <Route path=path!("/register") view=RegisterPage/>
                    </Routes>
                </div>
            </main>

            <footer class="site-footer">
                <div class="container">
                    "Recetario · Rust + Leptos + Axum + SQLite"
                </div>
            </footer>
        </Router>
    }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_body(App);
}
