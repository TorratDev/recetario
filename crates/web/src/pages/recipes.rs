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
pub fn RecipesPage() -> impl IntoView {
    let (search, set_search) = signal(String::new());
    let (difficulty, set_difficulty) = signal(String::from("all"));

    let recipes = Resource::new(
        move || (search.get(), difficulty.get()),
        move |(q, diff)| async move {
            let q_opt = if q.trim().is_empty() { None } else { Some(q) };
            let diff_opt = if diff == "all" { None } else { Some(diff) };
            list_recipes_fn(q_opt, diff_opt).await
        },
    );

    view! {
        <div class="row-actions" style="justify-content:space-between; margin-bottom:1.5rem;">
            <h1 style="margin:0;">"Recetas"</h1>
            <A href="/recipes/new" attr:class="btn">"+ Nueva receta"</A>
        </div>

        <div class="card" style="margin-bottom:1.5rem;">
            <div class="row-actions">
                <div class="field" style="flex:1; min-width:220px; margin-bottom:0;">
                    <label for="search">"Buscar"</label>
                    <input
                        id="search"
                        type="search"
                        placeholder="Buscar por título o descripción..."
                        prop:value=search
                        on:input=move |ev| set_search.set(event_target_value(&ev))
                    />
                </div>
                <div class="field" style="min-width:170px; margin-bottom:0;">
                    <label for="difficulty">"Dificultad"</label>
                    <select
                        id="difficulty"
                        prop:value=difficulty
                        on:change=move |ev| set_difficulty.set(event_target_value(&ev))
                    >
                        <option value="all">"Todas"</option>
                        <option value="easy">"Fácil"</option>
                        <option value="medium">"Media"</option>
                        <option value="hard">"Difícil"</option>
                    </select>
                </div>
            </div>
        </div>

        <Suspense fallback=move || view! { <p class="muted">"Buscando recetas..."</p> }>
            {move || {
                recipes.get().map(|res| match res {
                    Ok(items) if items.is_empty() => view! {
                        <div class="card">
                            <p class="muted">"No se encontraron recetas con ese filtro."</p>
                        </div>
                    }.into_any(),
                    Ok(items) => view! {
                        <div class="grid">
                            {items.into_iter().map(|r| {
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
                    Err(e) => view! { <p class="error-text">{format!("Error: {e}")}</p> }.into_any(),
                })
            }}
        </Suspense>
    }
}
