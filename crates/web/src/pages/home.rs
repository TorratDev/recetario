use leptos::prelude::*;
use leptos_router::components::A;
use recetario_core::Difficulty;

use crate::server_fns::list_recipes_fn;

fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Fácil",
        Difficulty::Medium => "Media",
        Difficulty::Hard => "Difícil",
    }
}

#[component]
pub fn HomePage() -> impl IntoView {
    let recent = Resource::new(|| (), |_| list_recipes_fn(None, None));

    view! {
        <section class="hero">
            <h1>"Tu recetario familiar, siempre a mano."</h1>
            <p>
                "Guarda recetas del hogar, digitaliza notas escritas a mano con IA local, escala raciones al instante y genera tu lista de la compra."
            </p>
            <div class="row-actions" style="justify-content:center;">
                <A href="/recipes" attr:class="btn">"Explorar recetas"</A>
                <A href="/recipes/new" attr:class="btn btn-outline">"Nueva receta / Escanear"</A>
            </div>
        </section>

        <h2 style="margin-bottom:1rem;">"Recetas recientes"</h2>
        <Suspense fallback=move || view! { <p class="muted">"Cargando recetas..."</p> }>
            {move || {
                recent.get().map(|res| match res {
                    Ok(items) if items.is_empty() => view! {
                        <div class="card">
                            <p class="muted">"Todavía no hay recetas. ¡Crea la primera o escanea una receta manuscrita!"</p>
                        </div>
                    }.into_any(),
                    Ok(items) => view! {
                        <div class="grid">
                            {items.into_iter().take(6).map(|r| {
                                let href = format!("/recipes/{}", r.id);
                                view! {
                                    <A href=href attr:class="card">
                                        <span class="badge">{difficulty_label(r.difficulty)}</span>
                                        <h3>{r.title}</h3>
                                        <p class="muted">{r.description}</p>
                                        <p class="muted">{format!("⏱️ {} min · 🍽️ {} raciones", r.prep_time + r.cook_time, r.servings)}</p>
                                    </A>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any(),
                    Err(e) => view! { <p class="error-text">{format!("Error al cargar recetas: {e}")}</p> }.into_any(),
                })
            }}
        </Suspense>
    }
}
