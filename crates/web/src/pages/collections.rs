use leptos::prelude::*;
use leptos_router::components::A;
use recetario_core::CreateCollectionRequest;

use crate::server_fns::{create_collection_fn, list_collections_fn};
use crate::use_auth_guard;

#[component]
pub fn CollectionsPage() -> AnyView {
    use_auth_guard();
    let (name, set_name) = signal(String::new());
    let (description, set_description) = signal(String::new());
    let (is_public, set_is_public) = signal(false);
    let (refresh_tick, set_refresh_tick) = signal(0_u32);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

    let collections = Resource::new(
        move || refresh_tick.get(),
        |_| async move { list_collections_fn().await },
    );

    let create_action = Action::new(move |req: &CreateCollectionRequest| {
        let req = req.clone();
        async move { create_collection_fn(req).await }
    });

    Effect::new(move |_| {
        if let Some(res) = create_action.value().get() {
            match res {
                Ok(_) => {
                    set_name.set(String::new());
                    set_description.set(String::new());
                    set_is_public.set(false);
                    set_error_msg.set(None);
                    set_refresh_tick.update(|n| *n += 1);
                }
                Err(e) => set_error_msg.set(Some(e.to_string())),
            }
        }
    });

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="page-head">
                    <h1>"Colecciones"</h1>
                </div>

                <div class="surface-panel">
                    <form
                        on:submit=move |ev| {
                            ev.prevent_default();
                            create_action.dispatch(CreateCollectionRequest {
                                name: name.get(),
                                description: description.get(),
                                is_public: is_public.get(),
                            });
                        }
                    >
                        <div class="row-actions">
                            <div class="field" style="flex:1; min-width:200px; margin-bottom:0;">
                                <label for="col-name">"Nombre de la colección"</label>
                                <input
                                    id="col-name"
                                    type="text"
                                    required
                                    placeholder="Ej. Comidas de domingo"
                                    prop:value=name
                                    on:input=move |ev| set_name.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field" style="flex:2; min-width:220px; margin-bottom:0;">
                                <label for="col-desc">"Descripción"</label>
                                <input
                                    id="col-desc"
                                    type="text"
                                    placeholder="Recetas favoritas de la familia"
                                    prop:value=description
                                    on:input=move |ev| set_description.set(event_target_value(&ev))
                                />
                            </div>
                            <label class="text-sm" style="display:flex; align-items:center; gap:0.45rem; font-weight:600; margin-top:1.4rem; cursor:pointer;">
                                <input
                                    type="checkbox"
                                    style="width:16px; height:16px; accent-color:var(--accent);"
                                    prop:checked=is_public
                                    on:change=move |ev| set_is_public.set(event_target_checked(&ev))
                                />
                                <span>"Pública"</span>
                            </label>
                            <button type="submit" class="btn" style="margin-top:1.4rem;">"Crear"</button>
                        </div>
                        {move || error_msg.get().map(|e| view! { <p class="error-text" style="margin:0.75rem 0 0;">{e}</p> })}
                    </form>
                </div>

                <Suspense fallback=move || view! { <p class="muted">"Cargando colecciones..."</p> }>
                    {move || {
                        collections.get().map(|res| match res {
                            Ok(list) if list.is_empty() => view! {
                                <div class="surface-panel">
                                    <p class="muted" style="margin:0;">"Aún no has creado ninguna colección."</p>
                                </div>
                            }.into_any(),
                            Ok(list) => view! {
                                <div class="recipe-grid">
                                    {list.into_iter().map(|c| {
                                        let href = format!("/collections/{}", c.id);
                                        let count = c.recipe_ids.len();
                                        let count_label = match count {
                                            0 => "0 recetas".to_string(),
                                            1 => "1 receta".to_string(),
                                            n => format!("{n} recetas"),
                                        };
                                        let desc = if c.description.trim().is_empty() {
                                            "Sin descripción".to_string()
                                        } else {
                                            c.description
                                        };
                                        view! {
                                            <A href=href attr:class="recipe-item">
                                                <span class="meta-line">{if c.is_public { "Pública" } else { "Privada" }}</span>
                                                <h3>{c.name}</h3>
                                                <p>{desc}</p>
                                                <span class="recipe-item-foot tabular">{count_label}</span>
                                            </A>
                                        }
                                    }).collect_view()}
                                </div>
                            }.into_any(),
                            Err(e) => view! {
                                <div class="surface-panel">
                                    <p class="muted" style="margin:0;">{format!("Inicia sesión para gestionar tus colecciones ({e}).")}</p>
                                </div>
                            }.into_any(),
                        })
                    }}
                </Suspense>
            </div>
        </div>
    }
    .into_any()
}
