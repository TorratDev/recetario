use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use recetario_core::Difficulty;

use crate::server_fns::{
    add_recipe_to_shopping_list_fn, create_share_link_fn, delete_recipe_fn, get_recipe_fn,
};

fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Fácil",
        Difficulty::Medium => "Media",
        Difficulty::Hard => "Difícil",
    }
}

fn format_scaled_qty(qty: Option<f64>, unit: &str, amount_text: &str, scale: f64) -> String {
    match qty {
        Some(q) => {
            let scaled = ((q * scale) * 100.0).round() / 100.0;
            if unit.is_empty() {
                format!("{scaled}")
            } else {
                format!("{scaled} {unit}")
            }
        }
        None => {
            if !amount_text.is_empty() {
                amount_text.to_string()
            } else {
                unit.to_string()
            }
        }
    }
}

#[component]
pub fn RecipeDetailPage() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    let id = move || params.read().get("id").unwrap_or_default();

    let recipe = Resource::new(id, |recipe_id| async move { get_recipe_fn(recipe_id).await });

    let (target_servings, set_target_servings) = signal(Option::<i32>::None);
    let (cook_mode, set_cook_mode) = signal(false);
    let (cook_step, set_cook_step) = signal(0_usize);
    let (status_msg, set_status_msg) = signal(Option::<String>::None);
    let (share_url, set_share_url) = signal(Option::<String>::None);

    let add_shop_action = Action::new(move |(rid, servings): &(String, i32)| {
        let rid = rid.clone();
        let servings = *servings;
        async move { add_recipe_to_shopping_list_fn(rid, servings).await }
    });

    Effect::new(move |_| {
        if let Some(res) = add_shop_action.value().get() {
            match res {
                Ok(items) => set_status_msg.set(Some(format!(
                    "Se añadieron {} ingredientes a tu lista de la compra.",
                    items.len()
                ))),
                Err(e) => set_status_msg.set(Some(format!("Error: {e}"))),
            }
        }
    });

    let share_action = Action::new(move |rid: &String| {
        let rid = rid.clone();
        async move { create_share_link_fn(rid).await }
    });

    Effect::new(move |_| {
        if let Some(res) = share_action.value().get() {
            match res {
                Ok(link) => set_share_url.set(Some(link.share_path)),
                Err(e) => set_status_msg.set(Some(format!("Error al compartir: {e}"))),
            }
        }
    });

    let delete_action = Action::new(move |rid: &String| {
        let rid = rid.clone();
        async move { delete_recipe_fn(rid).await }
    });

    Effect::new(move |_| {
        if let Some(res) = delete_action.value().get() {
            match res {
                Ok(()) => navigate("/recipes", Default::default()),
                Err(e) => set_status_msg.set(Some(format!("Error al eliminar: {e}"))),
            }
        }
    });

    view! {
        <Suspense fallback=move || view! { <p class="muted">"Cargando receta..."</p> }>
            {move || {
                recipe.get().map(|res| match res {
                    Err(e) => view! {
                        <div class="card">
                            <p class="error-text">{format!("No se pudo cargar la receta: {e}")}</p>
                        </div>
                    }.into_any(),
                    Ok(r) => {
                        let base_servings = r.servings.max(1);
                        let current_servings = move || target_servings.get().unwrap_or(base_servings);
                        let scale = move || f64::from(current_servings()) / f64::from(base_servings);
                        let r_id_shop = r.id.clone();
                        let r_id_share = r.id.clone();
                        let r_id_del = r.id.clone();
                        let inst_len = r.instructions.len();
                        let instructions_for_cook = r.instructions.clone();

                        view! {
                            <div class="card" style="margin-bottom:1.5rem;">
                                <div class="row-actions" style="justify-content:space-between;">
                                    <span class="badge">{difficulty_label(r.difficulty)}</span>
                                    <div class="row-actions">
                                        <button
                                            type="button"
                                            class="btn btn-outline"
                                            on:click=move |_| {
                                                set_cook_step.set(0);
                                                set_cook_mode.update(|v| *v = !*v);
                                            }
                                        >
                                            {move || if cook_mode.get() { "Salir del modo cocina" } else { "🍳 Modo cocina" }}
                                        </button>
                                        {if r.is_owner {
                                            view! {
                                                <button
                                                    type="button"
                                                    class="btn btn-outline"
                                                    on:click=move |_| { share_action.dispatch(r_id_share.clone()); }
                                                >
                                                    "Compartir"
                                                </button>
                                                <button
                                                    type="button"
                                                    class="btn btn-danger"
                                                    on:click=move |_| { delete_action.dispatch(r_id_del.clone()); }
                                                >
                                                    "Eliminar"
                                                </button>
                                            }.into_any()
                                        } else {
                                            ().into_any()
                                        }}
                                    </div>
                                </div>

                                <h1 style="margin:0.25rem 0;">{r.title.clone()}</h1>
                                {(!r.description.is_empty()).then(|| view! { <p class="muted">{r.description.clone()}</p> })}
                                <p class="muted">
                                    {format!(
                                        "⏱️ Prep: {} min · Cocción: {} min · Categoría: {} · Cocina: {}",
                                        r.prep_time,
                                        r.cook_time,
                                        if r.category.is_empty() { "General" } else { &r.category },
                                        if r.cuisine.is_empty() { "Casera" } else { &r.cuisine }
                                    )}
                                </p>

                                {r.source_scan_upload_id.clone().map(|uid| {
                                    let scan_href = format!("/uploads/{uid}");
                                    view! {
                                        <p class="muted">
                                            "📄 Digitalizada desde nota manuscrita: "
                                            <a href=scan_href target="_blank" style="text-decoration:underline; color:var(--accent);">"Ver foto original"</a>
                                        </p>
                                    }
                                })}

                                {move || share_url.get().map(|url| view! {
                                    <p class="success-text">{format!("Enlace público de solo lectura: {url}")}</p>
                                })}
                                {move || status_msg.get().map(|msg| view! { <p class="success-text">{msg}</p> })}
                            </div>

                            {move || if cook_mode.get() && inst_len > 0 {
                                let idx = cook_step.get().min(inst_len.saturating_sub(1));
                                let step = &instructions_for_cook[idx];
                                let text = step.text.clone();
                                let dur = step.duration_minutes;
                                view! {
                                    <div class="cook-mode-card">
                                        <div class="row-actions" style="justify-content:space-between; margin-bottom:1rem;">
                                            <span class="badge">{format!("Paso {} de {}", idx + 1, inst_len)}</span>
                                            {dur.map(|m| view! { <span class="badge">{format!("⏲️ {m} min")}</span> })}
                                        </div>
                                        <p style="font-size:1.35rem; font-weight:500; margin:0 0 1.5rem;">{text}</p>
                                        <div class="row-actions">
                                            <button
                                                type="button"
                                                class="btn btn-outline"
                                                disabled=idx == 0
                                                on:click=move |_| set_cook_step.update(|s| *s = s.saturating_sub(1))
                                            >
                                                "← Anterior"
                                            </button>
                                            <button
                                                type="button"
                                                class="btn"
                                                disabled=idx + 1 >= inst_len
                                                on:click=move |_| set_cook_step.update(|s| if *s + 1 < inst_len { *s += 1 })
                                            >
                                                "Siguiente →"
                                            </button>
                                        </div>
                                    </div>
                                }.into_any()
                            } else {
                                ().into_any()
                            }}

                            <div class="grid">
                                <div class="card">
                                    <div class="row-actions" style="justify-content:space-between;">
                                        <h2 style="margin:0;">"Ingredientes"</h2>
                                        <div class="stepper">
                                            <button
                                                type="button"
                                                class="btn btn-outline"
                                                on:click=move |_| {
                                                    let cur = current_servings();
                                                    if cur > 1 {
                                                        set_target_servings.set(Some(cur - 1));
                                                    }
                                                }
                                            >"−"</button>
                                            <span>{move || format!("{} raciones", current_servings())}</span>
                                            <button
                                                type="button"
                                                class="btn btn-outline"
                                                on:click=move |_| {
                                                    let cur = current_servings();
                                                    set_target_servings.set(Some(cur + 1));
                                                }
                                            >"+"</button>
                                        </div>
                                    </div>

                                    {if r.ingredients.is_empty() {
                                        view! { <p class="muted">"Sin ingredientes registrados."</p> }.into_any()
                                    } else {
                                        view! {
                                            <ul style="padding-left:1.25rem; margin:0.5rem 0;">
                                                {r.ingredients.iter().map(|ing| {
                                                    let name = ing.name.clone();
                                                    let unit = ing.unit.clone();
                                                    let amount_text = ing.amount_text.clone();
                                                    let qty = ing.quantity;
                                                    view! {
                                                        <li style="margin-bottom:0.4rem;">
                                                            <strong>{name}</strong>
                                                            {move || {
                                                                let s = format_scaled_qty(qty, &unit, &amount_text, scale());
                                                                if s.is_empty() { String::new() } else { format!(" — {s}") }
                                                            }}
                                                        </li>
                                                    }
                                                }).collect_view()}
                                            </ul>
                                        }.into_any()
                                    }}

                                    <button
                                        type="button"
                                        class="btn"
                                        style="margin-top:0.75rem;"
                                        on:click=move |_| {
                                            add_shop_action.dispatch((r_id_shop.clone(), current_servings()));
                                        }
                                    >
                                        "🛒 Añadir a la lista de la compra"
                                    </button>
                                </div>

                                <div class="card">
                                    <h2 style="margin:0;">"Preparación"</h2>
                                    {if r.instructions.is_empty() {
                                        view! { <p class="muted">"Sin pasos registrados."</p> }.into_any()
                                    } else {
                                        view! {
                                            <ol style="padding-left:1.25rem; margin:0.5rem 0;">
                                                {r.instructions.iter().map(|step| {
                                                    view! {
                                                        <li style="margin-bottom:0.75rem;">
                                                            {step.text.clone()}
                                                            {step.duration_minutes.map(|m| view! {
                                                                <span class="badge" style="margin-left:0.5rem;">{format!("{m} min")}</span>
                                                            })}
                                                        </li>
                                                    }
                                                }).collect_view()}
                                            </ol>
                                        }.into_any()
                                    }}
                                </div>
                            </div>
                        }.into_any()
                    }
                })
            }}
        </Suspense>
    }
}
