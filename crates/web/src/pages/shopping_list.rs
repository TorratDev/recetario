use leptos::prelude::*;
use recetario_core::AddShoppingItemRequest;

use crate::server_fns::{
    add_shopping_item_fn, clear_checked_shopping_items_fn, list_shopping_items_fn,
    toggle_shopping_item_fn,
};
use crate::use_auth_guard;

#[component]
pub fn ShoppingListPage() -> AnyView {
    use_auth_guard();
    let (name, set_name) = signal(String::new());
    let (refresh_tick, set_refresh_tick) = signal(0_u32);
    let (feedback, set_feedback) = signal(Option::<String>::None);

    let items = Resource::new(
        move || refresh_tick.get(),
        |_| async move { list_shopping_items_fn().await },
    );

    let add_action = Action::new(move |item_name: &String| {
        let req = AddShoppingItemRequest {
            name: item_name.clone(),
            quantity: None,
            unit: String::new(),
            amount_text: String::new(),
        };
        async move { add_shopping_item_fn(req).await }
    });

    Effect::new(move |_| {
        if let Some(res) = add_action.value().get() {
            match res {
                Ok(_) => {
                    set_name.set(String::new());
                    set_feedback.set(None);
                    set_refresh_tick.update(|n| *n += 1);
                }
                Err(e) => set_feedback.set(Some(e.to_string())),
            }
        }
    });

    let toggle_action = Action::new(move |(id, checked): &(String, bool)| {
        let id = id.clone();
        let checked = *checked;
        async move { toggle_shopping_item_fn(id, checked).await }
    });

    Effect::new(move |_| {
        if let Some(Ok(_)) = toggle_action.value().get() {
            set_refresh_tick.update(|n| *n += 1);
        }
    });

    let clear_action = Action::new(move |_: &()| async move {
        clear_checked_shopping_items_fn().await
    });

    Effect::new(move |_| {
        if let Some(Ok(())) = clear_action.value().get() {
            set_refresh_tick.update(|n| *n += 1);
        }
    });

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="page-head">
                    <h1>"Lista de la compra"</h1>
                    <button
                        type="button"
                        class="btn btn-outline"
                        on:click=move |_| { clear_action.dispatch(()); }
                    >
                        "Limpiar marcados"
                    </button>
                </div>

                <div class="surface-panel">
                    <form
                        class="row-actions"
                        on:submit=move |ev| {
                            ev.prevent_default();
                            let n = name.get();
                            if !n.trim().is_empty() {
                                add_action.dispatch(n);
                            }
                        }
                    >
                        <div class="field" style="flex:1; min-width:220px; margin-bottom:0;">
                            <label for="item-name">"Producto"</label>
                            <input
                                id="item-name"
                                type="text"
                                placeholder="Ej. Tomates maduros, pan, leche..."
                                required
                                prop:value=name
                                on:input=move |ev| set_name.set(event_target_value(&ev))
                            />
                        </div>
                        <button type="submit" class="btn" style="align-self:flex-end;">"Añadir"</button>
                    </form>
                    {move || feedback.get().map(|err| view! { <p class="error-text" style="margin:0.75rem 0 0;">{err}</p> })}
                </div>

                <div class="checklist">
                    <Suspense fallback=move || view! { <p class="muted">"Cargando lista..."</p> }>
                        {move || {
                            items.get().map(|res| match res {
                                Ok(list) if list.is_empty() => view! {
                                    <p class="muted" style="padding:1rem 0;">"Tu lista de la compra está vacía. Añade productos manualmente o desde cualquier receta."</p>
                                }.into_any(),
                                Ok(list) => view! {
                                    <div>
                                        {list.into_iter().map(|item| {
                                            let id = item.id.clone();
                                            let checked = item.checked;
                                            let cls = if checked { "check-item done" } else { "check-item" };
                                            view! {
                                                <label class=cls>
                                                    <input
                                                        type="checkbox"
                                                        prop:checked=checked
                                                        on:change=move |_| {
                                                            toggle_action.dispatch((id.clone(), !checked));
                                                        }
                                                    />
                                                    <span>{item.name}</span>
                                                </label>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any(),
                                Err(e) => view! {
                                    <p class="muted" style="padding:1rem 0;">{format!("Inicia sesión para ver tu lista de la compra ({e}).")}</p>
                                }.into_any(),
                            })
                        }}
                    </Suspense>
                </div>
            </div>
        </div>
    }
    .into_any()
}
