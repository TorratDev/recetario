use leptos::prelude::*;
use leptos_router::components::A;
use recetario_core::Difficulty;

use crate::server_fns::list_recipes_fn;
use crate::CurrentUserResource;

fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Fácil",
        Difficulty::Medium => "Media",
        Difficulty::Hard => "Difícil",
    }
}

#[component]
pub fn RecipesPage() -> AnyView {
    let (search, set_search) = signal(String::new());
    let (difficulty, set_difficulty) = signal(String::from("all"));
    let current_user = expect_context::<CurrentUserResource>().0;

    let recipes = Resource::new(
        move || (search.get(), difficulty.get()),
        move |(q, diff)| async move {
            let q_opt = if q.trim().is_empty() { None } else { Some(q) };
            let diff_opt = if diff == "all" { None } else { Some(diff) };
            list_recipes_fn(q_opt, diff_opt).await
        },
    );

    let difficulty_options = [
        ("all", "Todas"),
        ("easy", "Fácil"),
        ("medium", "Media"),
        ("hard", "Difícil"),
    ];

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="page-head">
                    <h1>"Recetas"</h1>
                    <Suspense fallback=|| ()>
                        {move || match current_user.get() {
                            Some(Ok(Some(_))) => view! {
                                <A href="/recipes/new" attr:class="btn">"Nueva receta"</A>
                            }.into_any(),
                            _ => ().into_any(),
                        }}
                    </Suspense>
                </div>

                <div class="filter-bar">
                    <div class="field" style="flex:1; min-width:240px; margin-bottom:0;">
                        <label for="search">"Buscar"</label>
                        <input
                            id="search"
                            type="search"
                            placeholder="Buscar por título o descripción..."
                            prop:value=search
                            on:input=move |ev| set_search.set(event_target_value(&ev))
                        />
                    </div>

                    <div class="field" style="margin-bottom:0;">
                        <span class="text-sm" style="font-weight:600;">"Dificultad"</span>
                        <div class="segmented-control" role="radiogroup" aria-label="Filtrar por dificultad">
                            {difficulty_options.into_iter().map(|(val, label)| {
                                view! {
                                    <label class="segmented-option">
                                        <input
                                            type="radio"
                                            name="difficulty"
                                            value=val
                                            checked=move || difficulty.get() == val
                                            prop:checked=move || difficulty.get() == val
                                            on:change=move |_| set_difficulty.set(val.to_string())
                                        />
                                        <span>{label}</span>
                                    </label>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                </div>

                <Suspense fallback=move || view! { <p class="muted">"Buscando recetas..."</p> }>
                    {move || {
                        recipes.get().map(|res| match res {
                            Ok(items) if items.is_empty() => view! {
                                <div class="surface-panel">
                                    <p class="muted" style="margin:0;">"No se encontraron recetas con ese filtro."</p>
                                </div>
                            }.into_any(),
                            Ok(items) => view! {
                                <div class="recipe-grid">
                                    {items.into_iter().map(|r| {
                                        let href = format!("/recipes/{}", r.id);
                                        let total_min = r.prep_time + r.cook_time;
                                        let meta = if r.category.is_empty() {
                                            difficulty_label(r.difficulty).to_string()
                                        } else {
                                            format!("{} · {}", difficulty_label(r.difficulty), r.category)
                                        };
                                        let stats = format!("{total_min} min · {} raciones", r.servings);
                                        view! {
                                            <A href=href attr:class="recipe-item">
                                                {r.image_url.map(|url| view! {
                                                    <img src=url alt=r.title.clone() class="recipe-item-thumb"/>
                                                })}
                                                <span class="meta-line">{meta}</span>
                                                <h3>{r.title}</h3>
                                                <p>{r.description}</p>
                                                <span class="recipe-item-foot tabular">{stats}</span>
                                            </A>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any(),
                            Err(e) => view! { <p class="error-text">{format!("Error: {e}")}</p> }.into_any(),
                        })
                    }}
                </Suspense>
            </div>
        </div>
    }
    .into_any()
}
