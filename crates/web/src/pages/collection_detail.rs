use std::collections::HashSet;

use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};
use recetario_core::{Difficulty, UpdateCollectionRequest};

use crate::server_fns::{
    add_recipe_to_collection_fn, delete_collection_fn, get_collection_detail_fn, list_recipes_fn,
    remove_recipe_from_collection_fn, update_collection_fn,
};

fn difficulty_label(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "Fácil",
        Difficulty::Medium => "Media",
        Difficulty::Hard => "Difícil",
    }
}

#[component]
pub fn CollectionDetailPage() -> AnyView {
    let params = use_params_map();
    let navigate = use_navigate();
    let id = move || params.read().get("id").unwrap_or_default();

    let (refresh_tick, set_refresh_tick) = signal(0_u32);
    let (editing, set_editing) = signal(false);
    let (edit_name, set_edit_name) = signal(String::new());
    let (edit_description, set_edit_description) = signal(String::new());
    let (edit_is_public, set_edit_is_public) = signal(false);
    let (selected_recipe_id, set_selected_recipe_id) = signal(String::new());
    let (status_msg, set_status_msg) = signal(Option::<String>::None);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

    let detail = Resource::new(
        move || (id(), refresh_tick.get()),
        |(cid, _)| async move { get_collection_detail_fn(cid).await },
    );

    let all_recipes = Resource::new(
        move || refresh_tick.get(),
        |_| async move { list_recipes_fn(None, None).await },
    );

    let update_action = Action::new(move |(cid, req): &(String, UpdateCollectionRequest)| {
        let cid = cid.clone();
        let req = req.clone();
        async move { update_collection_fn(cid, req).await }
    });

    Effect::new(move |_| {
        if let Some(res) = update_action.value().get() {
            match res {
                Ok(_) => {
                    set_editing.set(false);
                    set_error_msg.set(None);
                    set_status_msg.set(Some("Colección actualizada.".to_string()));
                    set_refresh_tick.update(|n| *n += 1);
                }
                Err(e) => {
                    set_status_msg.set(None);
                    set_error_msg.set(Some(e.to_string()));
                }
            }
        }
    });

    let delete_action = Action::new(move |cid: &String| {
        let cid = cid.clone();
        async move { delete_collection_fn(cid).await }
    });

    Effect::new(move |_| {
        if let Some(res) = delete_action.value().get() {
            match res {
                Ok(()) => navigate("/collections", Default::default()),
                Err(e) => {
                    set_status_msg.set(None);
                    set_error_msg.set(Some(format!("Error al eliminar: {e}")));
                }
            }
        }
    });

    let add_recipe_action = Action::new(move |(cid, rid): &(String, String)| {
        let cid = cid.clone();
        let rid = rid.clone();
        async move { add_recipe_to_collection_fn(cid, rid).await }
    });

    Effect::new(move |_| {
        if let Some(res) = add_recipe_action.value().get() {
            match res {
                Ok(()) => {
                    set_selected_recipe_id.set(String::new());
                    set_error_msg.set(None);
                    set_status_msg.set(Some("Receta añadida a la colección.".to_string()));
                    set_refresh_tick.update(|n| *n += 1);
                }
                Err(e) => {
                    set_status_msg.set(None);
                    set_error_msg.set(Some(e.to_string()));
                }
            }
        }
    });

    let remove_recipe_action = Action::new(move |(cid, rid): &(String, String)| {
        let cid = cid.clone();
        let rid = rid.clone();
        async move { remove_recipe_from_collection_fn(cid, rid).await }
    });

    Effect::new(move |_| {
        if let Some(res) = remove_recipe_action.value().get() {
            match res {
                Ok(()) => {
                    set_error_msg.set(None);
                    set_status_msg.set(Some("Receta quitada de la colección.".to_string()));
                    set_refresh_tick.update(|n| *n += 1);
                }
                Err(e) => {
                    set_status_msg.set(None);
                    set_error_msg.set(Some(e.to_string()));
                }
            }
        }
    });

    view! {
        <div class="page-shell">
            <div class="container">
                <Suspense fallback=move || view! { <p class="muted">"Cargando colección..."</p> }>
                    {move || {
                        detail.get().map(|res| match res {
                            Err(e) => view! {
                                <div class="surface-panel">
                                    <p class="error-text" style="margin:0 0 0.75rem;">{format!("No se pudo cargar la colección: {e}")}</p>
                                    <A href="/collections" attr:class="text-link">"← Volver a colecciones"</A>
                                </div>
                            }.into_any(),
                            Ok(d) => {
                                let col = d.collection;
                                let is_owner = d.is_owner;
                                let recipes = d.recipes;
                                let col_id_edit = col.id.clone();
                                let col_id_del = col.id.clone();
                                let col_id_add = col.id.clone();
                                let col_id_remove = col.id.clone();

                                let prefill_name = col.name.clone();
                                let prefill_desc = col.description.clone();
                                let prefill_public = col.is_public;

                                let recipe_count = recipes.len();
                                let count_label = match recipe_count {
                                    0 => "0 recetas".to_string(),
                                    1 => "1 receta".to_string(),
                                    n => format!("{n} recetas"),
                                };
                                let visibility_label = if col.is_public { "Pública" } else { "Privada" };
                                let meta_top = format!("{visibility_label} · {count_label}");
                                let existing_ids: HashSet<String> = col.recipe_ids.iter().cloned().collect();

                                view! {
                                    <header class="recipe-header">
                                        <div style="margin-bottom:0.75rem;">
                                            <A href="/collections" attr:class="text-link">"← Volver a colecciones"</A>
                                        </div>
                                        <div class="recipe-header-top">
                                            <span class="meta-line">{meta_top}</span>
                                            {if is_owner {
                                                view! {
                                                    <div class="row-actions">
                                                        <button
                                                            type="button"
                                                            class="btn btn-outline"
                                                            on:click=move |_| {
                                                                if !editing.get() {
                                                                    set_edit_name.set(prefill_name.clone());
                                                                    set_edit_description.set(prefill_desc.clone());
                                                                    set_edit_is_public.set(prefill_public);
                                                                }
                                                                set_editing.update(|v| *v = !*v);
                                                            }
                                                        >
                                                            {move || if editing.get() { "Cancelar edición" } else { "Editar" }}
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-danger"
                                                            disabled=move || delete_action.pending().get()
                                                            on:click=move |_| {
                                                                delete_action.dispatch(col_id_del.clone());
                                                            }
                                                        >
                                                            "Eliminar"
                                                        </button>
                                                    </div>
                                                }.into_any()
                                            } else {
                                                ().into_any()
                                            }}
                                        </div>

                                        <h1>{col.name.clone()}</h1>
                                        {(!col.description.trim().is_empty()).then(|| view! {
                                            <p class="muted prose" style="margin:0;">{col.description.clone()}</p>
                                        })}

                                        {move || status_msg.get().map(|msg| view! {
                                            <p class="success-text" style="margin:0.85rem 0 0;">{msg}</p>
                                        })}
                                        {move || error_msg.get().map(|err| view! {
                                            <p class="error-text" style="margin:0.85rem 0 0;">{err}</p>
                                        })}
                                    </header>

                                    {move || if editing.get() && is_owner {
                                        let cid = col_id_edit.clone();
                                        view! {
                                            <div class="surface-panel">
                                                <h2 style="font-size:1.15rem; margin-bottom:1rem;">"Editar colección"</h2>
                                                <form
                                                    on:submit=move |ev| {
                                                        ev.prevent_default();
                                                        update_action.dispatch((
                                                            cid.clone(),
                                                            UpdateCollectionRequest {
                                                                name: edit_name.get(),
                                                                description: edit_description.get(),
                                                                is_public: edit_is_public.get(),
                                                            },
                                                        ));
                                                    }
                                                >
                                                    <div class="row-actions">
                                                        <div class="field" style="flex:1; min-width:200px; margin-bottom:0;">
                                                            <label for="edit-col-name">"Nombre"</label>
                                                            <input
                                                                id="edit-col-name"
                                                                type="text"
                                                                required
                                                                prop:value=edit_name
                                                                on:input=move |ev| set_edit_name.set(event_target_value(&ev))
                                                            />
                                                        </div>
                                                        <div class="field" style="flex:2; min-width:220px; margin-bottom:0;">
                                                            <label for="edit-col-desc">"Descripción"</label>
                                                            <input
                                                                id="edit-col-desc"
                                                                type="text"
                                                                prop:value=edit_description
                                                                on:input=move |ev| set_edit_description.set(event_target_value(&ev))
                                                            />
                                                        </div>
                                                        <label class="text-sm" style="display:flex; align-items:center; gap:0.45rem; font-weight:600; margin-top:1.4rem; cursor:pointer;">
                                                            <input
                                                                type="checkbox"
                                                                style="width:16px; height:16px; accent-color:var(--accent);"
                                                                prop:checked=edit_is_public
                                                                on:change=move |ev| set_edit_is_public.set(event_target_checked(&ev))
                                                            />
                                                            <span>"Pública"</span>
                                                        </label>
                                                    </div>
                                                    <div class="row-actions" style="margin-top:1rem;">
                                                        <button
                                                            type="submit"
                                                            class="btn"
                                                            disabled=move || update_action.pending().get()
                                                        >
                                                            "Guardar cambios"
                                                        </button>
                                                        <button
                                                            type="button"
                                                            class="btn btn-outline"
                                                            on:click=move |_| set_editing.set(false)
                                                        >
                                                            "Cancelar"
                                                        </button>
                                                    </div>
                                                </form>
                                            </div>
                                        }.into_any()
                                    } else {
                                        ().into_any()
                                    }}

                                    {if is_owner {
                                        let cid = col_id_add.clone();
                                        let existing_for_picker = existing_ids.clone();
                                        view! {
                                            <div class="surface-panel">
                                                <Suspense fallback=move || view! { <p class="muted" style="margin:0;">"Cargando recetas disponibles..."</p> }>
                                                    {move || {
                                                        let cid = cid.clone();
                                                        let existing_for_picker = existing_for_picker.clone();
                                                        all_recipes.get().map(|r_res| match r_res {
                                                            Ok(all) => {
                                                                let available: Vec<_> = all
                                                                    .into_iter()
                                                                    .filter(|r| !existing_for_picker.contains(&r.id))
                                                                    .collect();
                                                                if available.is_empty() {
                                                                    view! {
                                                                        <p class="muted" style="margin:0;">"Todas las recetas disponibles ya están en esta colección (o aún no hay recetas)."</p>
                                                                    }.into_any()
                                                                } else {
                                                                    view! {
                                                                        <form
                                                                            class="row-actions"
                                                                            on:submit=move |ev| {
                                                                                ev.prevent_default();
                                                                                let rid = selected_recipe_id.get();
                                                                                if !rid.is_empty() {
                                                                                    add_recipe_action.dispatch((cid.clone(), rid));
                                                                                }
                                                                            }
                                                                        >
                                                                            <div class="field" style="flex:1; min-width:240px; margin-bottom:0;">
                                                                                <label for="add-recipe-select">"Añadir receta a la colección"</label>
                                                                                <select
                                                                                    id="add-recipe-select"
                                                                                    prop:value=selected_recipe_id
                                                                                    on:change=move |ev| set_selected_recipe_id.set(event_target_value(&ev))
                                                                                >
                                                                                    <option value="">"Selecciona una receta..."</option>
                                                                                    {available.into_iter().map(|r| view! {
                                                                                        <option value=r.id>{r.title}</option>
                                                                                    }).collect_view()}
                                                                                </select>
                                                                            </div>
                                                                            <button
                                                                                type="submit"
                                                                                class="btn"
                                                                                style="align-self:flex-end;"
                                                                                disabled=move || selected_recipe_id.get().is_empty() || add_recipe_action.pending().get()
                                                                            >
                                                                                "Añadir receta"
                                                                            </button>
                                                                        </form>
                                                                    }.into_any()
                                                                }
                                                            }
                                                            Err(e) => view! {
                                                                <p class="error-text" style="margin:0;">{format!("No se pudieron cargar las recetas: {e}")}</p>
                                                            }.into_any(),
                                                        })
                                                    }}
                                                </Suspense>
                                            </div>
                                        }.into_any()
                                    } else {
                                        ().into_any()
                                    }}

                                    {if recipes.is_empty() {
                                        view! {
                                            <div class="surface-panel">
                                                <p class="muted" style="margin:0;">"Esta colección aún no tiene recetas."</p>
                                            </div>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <div class="recipe-grid">
                                                {recipes.into_iter().map(|r| {
                                                    let href = format!("/recipes/{}", r.id);
                                                    let r_id = r.id.clone();
                                                    let cid = col_id_remove.clone();
                                                    let total_min = r.prep_time + r.cook_time;
                                                    let meta = if r.category.is_empty() {
                                                        difficulty_label(r.difficulty).to_string()
                                                    } else {
                                                        format!("{} · {}", difficulty_label(r.difficulty), r.category)
                                                    };
                                                    let stats = format!("{total_min} min · {} raciones", r.servings);
                                                    view! {
                                                        <div class="recipe-item">
                                                            <A href=href attr:class="recipe-item-link">
                                                                {r.image_url.map(|url| view! {
                                                                    <img src=url alt=r.title.clone() class="recipe-item-thumb"/>
                                                                })}
                                                                <span class="meta-line">{meta}</span>
                                                                <h3>{r.title}</h3>
                                                                <p>{r.description}</p>
                                                            </A>
                                                            <div class="recipe-item-foot recipe-item-foot-row tabular">
                                                                <span>{stats}</span>
                                                                {if is_owner {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn btn-outline btn-sm"
                                                                            disabled=move || remove_recipe_action.pending().get()
                                                                            on:click=move |_| {
                                                                                remove_recipe_action.dispatch((cid.clone(), r_id.clone()));
                                                                            }
                                                                        >
                                                                            "Quitar"
                                                                        </button>
                                                                    }.into_any()
                                                                } else {
                                                                    ().into_any()
                                                                }}
                                                            </div>
                                                        </div>
                                                    }
                                                }).collect_view()}
                                            </div>
                                        }.into_any()
                                    }}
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
