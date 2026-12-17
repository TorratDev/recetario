use std::collections::HashSet;

use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};
use recetario_core::Difficulty;

use crate::server_fns::{
    add_recipe_to_collection_fn, add_recipe_to_shopping_list_fn, create_share_link_fn,
    delete_recipe_fn, get_recipe_fn, list_collections_fn, remove_recipe_from_collection_fn,
};
use crate::CurrentUserResource;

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
pub fn RecipeDetailPage() -> AnyView {
    let params = use_params_map();
    let navigate = use_navigate();
    let current_user = expect_context::<CurrentUserResource>().0;
    let id = move || params.read().get("id").unwrap_or_default();

    let recipe = Resource::new(id, |recipe_id| async move { get_recipe_fn(recipe_id).await });

    let (target_servings, set_target_servings) = signal(Option::<i32>::None);
    let (cook_mode, set_cook_mode) = signal(false);
    let (cook_step, set_cook_step) = signal(0_usize);
    let (shop_select_mode, set_shop_select_mode) = signal(false);
    let (selected_ing_indices, set_selected_ing_indices) = signal(HashSet::<usize>::new());
    let (status_msg, set_status_msg) = signal(Option::<String>::None);
    let (share_url, set_share_url) = signal(Option::<String>::None);
    let (show_collections, set_show_collections) = signal(false);
    let (collections_tick, set_collections_tick) = signal(0_u32);

    let user_collections = Resource::new(
        move || {
            let logged_in = matches!(current_user.get(), Some(Ok(Some(_))));
            (logged_in, collections_tick.get())
        },
        |(logged_in, _)| async move {
            if logged_in {
                list_collections_fn().await
            } else {
                Ok(Vec::new())
            }
        },
    );

    let toggle_collection_action = Action::new(
        move |(cid, cname, rid, add): &(String, String, String, bool)| {
            let cid = cid.clone();
            let cname = cname.clone();
            let rid = rid.clone();
            let add = *add;
            async move {
                if add {
                    add_recipe_to_collection_fn(cid, rid)
                        .await
                        .map(|()| format!("Añadida a «{cname}»."))
                } else {
                    remove_recipe_from_collection_fn(cid, rid)
                        .await
                        .map(|()| format!("Quitada de «{cname}»."))
                }
            }
        },
    );

    Effect::new(move |_| {
        if let Some(res) = toggle_collection_action.value().get() {
            match res {
                Ok(msg) => {
                    set_status_msg.set(Some(msg));
                    set_collections_tick.update(|n| *n += 1);
                }
                Err(e) => set_status_msg.set(Some(format!("Error: {e}"))),
            }
        }
    });

    let add_shop_action = Action::new(move |(rid, names): &(String, Vec<String>)| {
        let rid = rid.clone();
        let names = names.clone();
        async move { add_recipe_to_shopping_list_fn(rid, names).await }
    });

    Effect::new(move |_| {
        if let Some(res) = add_shop_action.value().get() {
            match res {
                Ok(items) => {
                    set_shop_select_mode.set(false);
                    let msg = match items.len() {
                        0 => "Esos productos ya estaban en tu lista de la compra.".to_string(),
                        1 => "Se añadió 1 producto a tu lista de la compra.".to_string(),
                        n => format!("Se añadieron {n} productos a tu lista de la compra."),
                    };
                    set_status_msg.set(Some(msg));
                }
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
        <div class="page-shell">
            <div class="container">
                <Suspense fallback=move || view! { <p class="muted">"Cargando receta..."</p> }>
                    {move || {
                        recipe.get().map(|res| match res {
                            Err(e) => view! {
                                <div class="surface-panel">
                                    <p class="error-text" style="margin:0;">{format!("No se pudo cargar la receta: {e}")}</p>
                                </div>
                            }.into_any(),
                            Ok(r) => {
                                let base_servings = r.servings.max(1);
                                let current_servings = move || target_servings.get().unwrap_or(base_servings);
                                let scale = move || f64::from(current_servings()) / f64::from(base_servings);
                                let r_id_shop = r.id.clone();
                                let r_id_share = r.id.clone();
                                let r_id_del = r.id.clone();
                                let r_id_col = r.id.clone();
                                let inst_len = r.instructions.len();
                                let instructions_for_cook = r.instructions.clone();

                                let cat_label = if r.category.is_empty() { "General" } else { &r.category };
                                let cuisine_label = if r.cuisine.is_empty() { "Casera" } else { &r.cuisine };
                                let meta_top = format!(
                                    "{} · {} · {}",
                                    difficulty_label(r.difficulty),
                                    cat_label,
                                    cuisine_label
                                );
                                let total_time = r.prep_time + r.cook_time;

                                view! {
                                    <header class="recipe-header">
                                        <div class="recipe-header-top">
                                            <span class="meta-line">{meta_top}</span>
                                            <div class="row-actions">
                                                <button
                                                    type="button"
                                                    class="btn btn-outline"
                                                    on:click=move |_| {
                                                        set_cook_step.set(0);
                                                        set_cook_mode.update(|v| *v = !*v);
                                                    }
                                                >
                                                    {move || if cook_mode.get() { "Salir del modo cocina" } else { "Modo cocina" }}
                                                </button>
                                                <Suspense fallback=|| ()>
                                                    {move || match current_user.get() {
                                                        Some(Ok(Some(_))) => view! {
                                                            <button
                                                                type="button"
                                                                class="btn btn-outline"
                                                                on:click=move |_| set_show_collections.update(|v| *v = !*v)
                                                            >
                                                                "Colecciones"
                                                            </button>
                                                        }.into_any(),
                                                        _ => ().into_any(),
                                                    }}
                                                </Suspense>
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

                                        <h1>{r.title.clone()}</h1>
                                        {(!r.description.is_empty()).then(|| view! {
                                            <p class="muted prose" style="margin:0;">{r.description.clone()}</p>
                                        })}

                                        {r.image_url.clone().map(|url| view! {
                                            <img src=url alt=r.title.clone() class="recipe-detail-cover"/>
                                        })}

                                        <div class="recipe-meta-strip tabular">
                                            <span>{format!("Preparación: {} min", r.prep_time)}</span>
                                            <span>{format!("Cocción: {} min", r.cook_time)}</span>
                                            <span>{format!("Total: {total_time} min")}</span>
                                        </div>

                                        {r.source_scan_upload_id.clone().map(|uid| {
                                            let scan_href = format!("/uploads/{uid}");
                                            view! {
                                                <p class="text-sm muted" style="margin:0.85rem 0 0;">
                                                    "Digitalizada desde archivo original: "
                                                    <a href=scan_href target="_blank" class="text-link">"Ver documento original"</a>
                                                </p>
                                            }
                                        })}

                                        {move || share_url.get().map(|url| view! {
                                            <p class="success-text" style="margin:0.85rem 0 0;">{format!("Enlace público de solo lectura: {url}")}</p>
                                        })}
                                        {move || status_msg.get().map(|msg| view! {
                                            <p class="success-text" style="margin:0.85rem 0 0;">{msg}</p>
                                        })}
                                    </header>

                                    {move || if show_collections.get() {
                                        let r_id_col = r_id_col.clone();
                                        view! {
                                            <section class="surface-panel collection-picker" aria-label="Guardar en colecciones">
                                                <div class="panel-head" style="margin-bottom:0.75rem;">
                                                    <h2 style="font-size:1.1rem;">"Guardar en colección"</h2>
                                                    <button
                                                        type="button"
                                                        class="text-btn"
                                                        on:click=move |_| set_show_collections.set(false)
                                                    >
                                                        "Cerrar"
                                                    </button>
                                                </div>
                                                <Suspense fallback=move || view! { <p class="muted" style="margin:0;">"Cargando colecciones..."</p> }>
                                                    {move || {
                                                        let r_id_col = r_id_col.clone();
                                                        user_collections.get().map(|res| match res {
                                                            Ok(list) if list.is_empty() => view! {
                                                                <p class="muted" style="margin:0;">
                                                                    "Aún no tienes colecciones. "
                                                                    <A href="/collections" attr:class="text-link">"Crear colección"</A>
                                                                </p>
                                                            }.into_any(),
                                                            Ok(list) => view! {
                                                                <div class="collection-picker-list">
                                                                    {list.into_iter().map(|c| {
                                                                        let cid = c.id.clone();
                                                                        let cname = c.name.clone();
                                                                        let rid = r_id_col.clone();
                                                                        let is_member = c.recipe_ids.contains(&rid);
                                                                        view! {
                                                                            <label class="collection-picker-item">
                                                                                <input
                                                                                    type="checkbox"
                                                                                    prop:checked=is_member
                                                                                    disabled=move || toggle_collection_action.pending().get()
                                                                                    on:change=move |_| {
                                                                                        toggle_collection_action.dispatch((
                                                                                            cid.clone(),
                                                                                            cname.clone(),
                                                                                            rid.clone(),
                                                                                            !is_member,
                                                                                        ));
                                                                                    }
                                                                                />
                                                                                <span>{c.name}</span>
                                                                                <span class="muted text-sm">{if c.is_public { "Pública" } else { "Privada" }}</span>
                                                                            </label>
                                                                        }
                                                                    }).collect_view()}
                                                                </div>
                                                            }.into_any(),
                                                            Err(e) => view! {
                                                                <p class="error-text" style="margin:0;">{format!("Error al cargar colecciones: {e}")}</p>
                                                            }.into_any(),
                                                        })
                                                    }}
                                                </Suspense>
                                            </section>
                                        }.into_any()
                                    } else {
                                        ().into_any()
                                    }}

                                    {move || if cook_mode.get() && inst_len > 0 {
                                        let idx = cook_step.get().min(inst_len.saturating_sub(1));
                                        let step = &instructions_for_cook[idx];
                                        let text = step.text.clone();
                                        let dur = step.duration_minutes;
                                        view! {
                                            <section class="cook-stage" aria-live="polite">
                                                <div class="cook-stage-top tabular">
                                                    <span>{format!("Paso {} de {}", idx + 1, inst_len)}</span>
                                                    {dur.map(|m| view! { <span>{format!("{m} min")}</span> })}
                                                </div>
                                                <p class="cook-stage-text">{text}</p>
                                                <div class="row-actions">
                                                    <button
                                                        type="button"
                                                        class="btn btn-dark-outline"
                                                        disabled=idx == 0
                                                        on:click=move |_| set_cook_step.update(|s| *s = s.saturating_sub(1))
                                                    >
                                                        "Anterior"
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="btn btn-bright"
                                                        disabled=idx + 1 >= inst_len
                                                        on:click=move |_| set_cook_step.update(|s| if *s + 1 < inst_len { *s += 1 })
                                                    >
                                                        "Siguiente"
                                                    </button>
                                                </div>
                                            </section>
                                        }.into_any()
                                    } else {
                                        ().into_any()
                                    }}

                                    <div class="recipe-sheet">
                                        <aside class="ingredients-panel">
                                            <div class="panel-head">
                                                <h2>"Ingredientes"</h2>
                                                <div class="stepper tabular">
                                                    <button
                                                        type="button"
                                                        class="stepper-btn"
                                                        aria-label="Reducir raciones"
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
                                                        class="stepper-btn"
                                                        aria-label="Aumentar raciones"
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
                                                    <ul class="ingredient-list">
                                                        {r.ingredients.iter().enumerate().map(|(idx, ing)| {
                                                            let name = ing.name.clone();
                                                            let unit = ing.unit.clone();
                                                            let amount_text = ing.amount_text.clone();
                                                            let qty = ing.quantity;
                                                            view! {
                                                                {move || {
                                                                    let name = name.clone();
                                                                    let unit = unit.clone();
                                                                    let amount_text = amount_text.clone();
                                                                    if shop_select_mode.get() {
                                                                        view! {
                                                                            <li>
                                                                                <label class="ingredient-row ingredient-row--selectable">
                                                                                    <span class="ingredient-row-main">
                                                                                        <input
                                                                                            type="checkbox"
                                                                                            class="ingredient-check"
                                                                                            prop:checked=move || selected_ing_indices.get().contains(&idx)
                                                                                            on:change=move |_| {
                                                                                                set_selected_ing_indices.update(|set| {
                                                                                                    if !set.remove(&idx) {
                                                                                                        set.insert(idx);
                                                                                                    }
                                                                                                });
                                                                                            }
                                                                                        />
                                                                                        <span>{name}</span>
                                                                                    </span>
                                                                                    <span class="ingredient-qty tabular">
                                                                                        {move || format_scaled_qty(qty, &unit, &amount_text, scale())}
                                                                                    </span>
                                                                                </label>
                                                                            </li>
                                                                        }.into_any()
                                                                    } else {
                                                                        view! {
                                                                            <li class="ingredient-row">
                                                                                <span>{name}</span>
                                                                                <span class="ingredient-qty tabular">
                                                                                    {move || format_scaled_qty(qty, &unit, &amount_text, scale())}
                                                                                </span>
                                                                            </li>
                                                                        }.into_any()
                                                                    }
                                                                }}
                                                            }
                                                        }).collect_view()}
                                                    </ul>
                                                }.into_any()
                                            }}

                                            {
                                                let ingredient_names_all: Vec<String> =
                                                    r.ingredients.iter().map(|i| i.name.clone()).collect();
                                                let ing_count = ingredient_names_all.len();
                                                let stored_names = StoredValue::new(ingredient_names_all);

                                                view! {
                                                    <Suspense fallback=|| ()>
                                                        {move || match current_user.get() {
                                                            Some(Ok(Some(_))) if ing_count > 0 => {
                                                                let r_id_shop = r_id_shop.clone();
                                                                if !shop_select_mode.get() {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn"
                                                                            style="width:100%;"
                                                                            on:click=move |_| {
                                                                                set_status_msg.set(None);
                                                                                set_selected_ing_indices.set((0..ing_count).collect());
                                                                                set_shop_select_mode.set(true);
                                                                            }
                                                                        >
                                                                            "Añadir a la lista de la compra"
                                                                        </button>
                                                                    }.into_any()
                                                                } else {
                                                                    view! {
                                                                        <div class="shop-picker-controls">
                                                                            <div class="shop-picker-bar">
                                                                                <span>"Marca los productos que necesitas comprar"</span>
                                                                                <button
                                                                                    type="button"
                                                                                    class="text-btn"
                                                                                    on:click=move |_| {
                                                                                        let all_selected = selected_ing_indices.get().len() == ing_count;
                                                                                        if all_selected {
                                                                                            set_selected_ing_indices.set(HashSet::new());
                                                                                        } else {
                                                                                            set_selected_ing_indices.set((0..ing_count).collect());
                                                                                        }
                                                                                    }
                                                                                >
                                                                                    {move || if selected_ing_indices.get().len() == ing_count { "Ninguno" } else { "Todos" }}
                                                                                </button>
                                                                            </div>
                                                                            <div class="shop-picker-actions">
                                                                                <button
                                                                                    type="button"
                                                                                    class="btn"
                                                                                    disabled=move || selected_ing_indices.get().is_empty() || add_shop_action.pending().get()
                                                                                    on:click=move |_| {
                                                                                        let chosen = selected_ing_indices.get();
                                                                                        let names: Vec<String> = stored_names
                                                                                            .get_value()
                                                                                            .into_iter()
                                                                                            .enumerate()
                                                                                            .filter_map(|(i, n)| chosen.contains(&i).then_some(n))
                                                                                            .collect();
                                                                                        if !names.is_empty() {
                                                                                            add_shop_action.dispatch((r_id_shop.clone(), names));
                                                                                        }
                                                                                    }
                                                                                >
                                                                                    {move || format!("Añadir ({})", selected_ing_indices.get().len())}
                                                                                </button>
                                                                                <button
                                                                                    type="button"
                                                                                    class="btn btn-outline"
                                                                                    on:click=move |_| {
                                                                                        set_shop_select_mode.set(false);
                                                                                    }
                                                                                >
                                                                                    "Cancelar"
                                                                                </button>
                                                                            </div>
                                                                        </div>
                                                                    }.into_any()
                                                                }
                                                            }
                                                            _ => ().into_any(),
                                                        }}
                                                    </Suspense>
                                                }
                                            }
                                        </aside>

                                        <section class="instructions-panel">
                                            <h2>"Preparación"</h2>
                                            {if r.instructions.is_empty() {
                                                view! { <p class="muted">"Sin pasos registrados."</p> }.into_any()
                                            } else {
                                                view! {
                                                    <ol class="instruction-list">
                                                        {r.instructions.iter().enumerate().map(|(i, step)| {
                                                            view! {
                                                                <li class="instruction-step">
                                                                    <span class="step-num tabular">{format!("{}", i + 1)}</span>
                                                                    <div>
                                                                        <p class="prose" style="margin:0;">{step.text.clone()}</p>
                                                                        {step.duration_minutes.map(|m| view! {
                                                                            <span class="step-dur tabular">{format!("{m} min")}</span>
                                                                        })}
                                                                    </div>
                                                                </li>
                                                            }
                                                        }).collect_view()}
                                                    </ol>
                                                }.into_any()
                                            }}
                                        </section>
                                    </div>
                                }.into_any()
                            }
                        })
                    }}
                </Suspense>
            </div>
        </div>
    }
    .into_any()
}
