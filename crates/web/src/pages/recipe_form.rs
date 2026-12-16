use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use recetario_core::{CreateRecipeRequest, Difficulty, NewIngredient, NewInstruction};

use crate::server_fns::create_recipe_fn;

#[derive(Clone, Debug, Default)]
struct IngredientRow {
    name: String,
    quantity: String,
    unit: String,
    amount_text: String,
}

#[derive(Clone, Debug, Default)]
struct InstructionRow {
    text: String,
    duration_minutes: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
enum OcrState {
    Idle,
    Processing { filename: String },
    Success { message: String },
    Error { message: String },
}

#[component]
pub fn RecipeFormPage() -> impl IntoView {
    let navigate = use_navigate();

    let (title, set_title) = signal(String::new());
    let (description, set_description) = signal(String::new());
    let (prep_time, set_prep_time) = signal(String::from("10"));
    let (cook_time, set_cook_time) = signal(String::from("25"));
    let (servings, set_servings) = signal(String::from("4"));
    let (difficulty, set_difficulty) = signal(String::from("medium"));
    let (category, set_category) = signal(String::new());
    let (cuisine, set_cuisine) = signal(String::new());
    let (tags_input, set_tags_input) = signal(String::new());
    let (scan_upload_id, _set_scan_upload_id) = signal(Option::<String>::None);
    let (ocr_state, _set_ocr_state) = signal(OcrState::Idle);
    let (hydrated, _set_hydrated) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| _set_hydrated.set(true));

    let (ingredients, set_ingredients) = signal(vec![IngredientRow::default()]);
    let (instructions, set_instructions) = signal(vec![InstructionRow::default()]);

    let create_action = Action::new(move |req: &CreateRecipeRequest| {
        let req = req.clone();
        async move { create_recipe_fn(req).await }
    });

    Effect::new(move |_| {
        if let Some(res) = create_action.value().get() {
            match res {
                Ok(created) => {
                    navigate(&format!("/recipes/{}", created.id), Default::default());
                }
                Err(e) => set_error_msg.set(Some(e.to_string())),
            }
        }
    });

    #[cfg(target_arch = "wasm32")]
    let on_scan_file = move |ev: leptos::ev::Event| {
        use gloo_net::http::Request;
        use recetario_core::{ApiErrorBody, OcrRecipeDraftResponse};
        use wasm_bindgen::JsCast;
        use web_sys::{FormData, HtmlInputElement};

        let Some(target) = ev.target() else { return };
        let Ok(input) = target.dyn_into::<HtmlInputElement>() else {
            return;
        };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };

        let filename = file.name();
        if file.size() == 0.0 {
            _set_ocr_state.set(OcrState::Error {
                message: "La imagen seleccionada está vacía.".to_string(),
            });
            input.set_value("");
            return;
        }

        let Ok(form) = FormData::new() else { return };
        let _ = form.append_with_blob("file", &file);

        _set_ocr_state.set(OcrState::Processing { filename });
        set_error_msg.set(None);

        wasm_bindgen_futures::spawn_local(async move {
            let resp = Request::post("/api/v1/recipes/ocr")
                .body(form)
                .expect("valid form body")
                .send()
                .await;

            match resp {
                Ok(r) if r.ok() => match r.json::<OcrRecipeDraftResponse>().await {
                    Ok(ocr) => {
                        let d = ocr.draft;
                        let ing_count = d.ingredients.len();
                        let step_count = d.instructions.len();
                        set_title.set(d.title);
                        set_description.set(d.description);
                        set_prep_time.set(d.prep_time.to_string());
                        set_cook_time.set(d.cook_time.to_string());
                        set_servings.set(d.servings.max(1).to_string());
                        set_difficulty.set(d.difficulty.as_str().to_string());
                        set_category.set(d.category);
                        set_cuisine.set(d.cuisine);
                        set_tags_input.set(d.tags.join(", "));
                        _set_scan_upload_id.set(Some(ocr.source_scan_upload_id));
                        if !d.ingredients.is_empty() {
                            set_ingredients.set(
                                d.ingredients
                                    .into_iter()
                                    .map(|i| IngredientRow {
                                        name: i.name,
                                        quantity: i.quantity.map(|q| q.to_string()).unwrap_or_default(),
                                        unit: i.unit,
                                        amount_text: i.amount_text,
                                    })
                                    .collect(),
                            );
                        }
                        if !d.instructions.is_empty() {
                            set_instructions.set(
                                d.instructions
                                    .into_iter()
                                    .map(|s| InstructionRow {
                                        text: s.text,
                                        duration_minutes: s
                                            .duration_minutes
                                            .map(|m| m.to_string())
                                            .unwrap_or_default(),
                                    })
                                    .collect(),
                            );
                        }
                        _set_ocr_state.set(OcrState::Success {
                            message: format!(
                                "Imagen procesada ({ing_count} ingredientes, {step_count} pasos). Revisa los datos y pulsa Guardar receta."
                            ),
                        });
                    }
                    Err(e) => _set_ocr_state.set(OcrState::Error {
                        message: format!("Error al leer respuesta OCR: {e}"),
                    }),
                },
                Ok(r) => {
                    let status = r.status();
                    let parsed_msg = match r.json::<ApiErrorBody>().await {
                        Ok(err) if !err.details.is_empty() => Some(err.details.join(" · ")),
                        Ok(err) if !err.message.trim().is_empty() => Some(err.message),
                        _ => None,
                    };
                    let message = parsed_msg.unwrap_or_else(|| match status {
                        401 => "Debes iniciar sesión para procesar imágenes.".to_string(),
                        413 => "La imagen supera el límite de 10 MB.".to_string(),
                        _ => format!("Error del servicio OCR (HTTP {status})."),
                    });
                    _set_ocr_state.set(OcrState::Error { message });
                }
                Err(e) => _set_ocr_state.set(OcrState::Error {
                    message: format!("Error de red al procesar la imagen: {e}"),
                }),
            }
            input.set_value("");
        });
    };

    #[cfg(not(target_arch = "wasm32"))]
    let on_scan_file = move |_: leptos::ev::Event| {};

    view! {
        <div class="page-shell">
            <div class="container">
                <div class="form-sheet">
                    <div class="page-head" style="margin-bottom:1.5rem;">
                        <h1>"Nueva receta"</h1>
                    </div>

                    <div
                        class="ocr-zone"
                        id="ocr-zone"
                        attr:data-hydrated=move || if hydrated.get() { "1" } else { "0" }
                    >
                        <h2>"Digitalizar receta manuscrita"</h2>
                        <p class="muted prose" style="margin:0 0 1rem;">
                            "Sube una foto de una receta escrita a mano. El modelo local extraerá los ingredientes y pasos para que los revises."
                        </p>
                        <input
                            id="ocr-file-input"
                            type="file"
                            accept="image/*"
                            prop:disabled=move || matches!(ocr_state.get(), OcrState::Processing { .. })
                            on:change=on_scan_file
                        />
                        {move || match ocr_state.get() {
                            OcrState::Idle => view! { <span></span> }.into_any(),
                            OcrState::Processing { filename } => view! {
                                <div class="ocr-status ocr-status--processing" role="status" aria-live="polite">
                                    <span class="ocr-spinner" aria-hidden="true"></span>
                                    <span>{format!("Procesando «{filename}» con Ollama local...")}</span>
                                </div>
                            }.into_any(),
                            OcrState::Success { message } => view! {
                                <div class="ocr-status ocr-status--success" role="status" aria-live="polite">
                                    <span>{message}</span>
                                </div>
                            }.into_any(),
                            OcrState::Error { message } => view! {
                                <div class="ocr-status ocr-status--error" role="alert" aria-live="assertive">
                                    <span>{message}</span>
                                </div>
                            }.into_any(),
                        }}
                        <div id="ocr-status-fallback" class="ocr-status" hidden aria-live="polite"></div>
                    </div>

                    <form on:submit=move |ev| {
                        ev.prevent_default();
                        set_error_msg.set(None);

                        let parsed_ings = ingredients
                            .get()
                            .into_iter()
                            .filter(|r| !r.name.trim().is_empty())
                            .map(|r| NewIngredient {
                                name: r.name,
                                quantity: r.quantity.trim().parse::<f64>().ok(),
                                unit: r.unit,
                                amount_text: r.amount_text,
                                notes: None,
                            })
                            .collect();

                        let parsed_insts = instructions
                            .get()
                            .into_iter()
                            .filter(|r| !r.text.trim().is_empty())
                            .map(|r| NewInstruction {
                                text: r.text,
                                duration_minutes: r.duration_minutes.trim().parse::<i32>().ok(),
                                temperature: None,
                            })
                            .collect();

                        let tags = tags_input
                            .get()
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();

                        let req = CreateRecipeRequest {
                            title: title.get(),
                            description: description.get(),
                            prep_time: prep_time.get().trim().parse().unwrap_or(0),
                            cook_time: cook_time.get().trim().parse().unwrap_or(0),
                            servings: servings.get().trim().parse().unwrap_or(1).max(1),
                            difficulty: Difficulty::parse(&difficulty.get()).unwrap_or(Difficulty::Medium),
                            category: category.get(),
                            cuisine: cuisine.get(),
                            image_url: None,
                            source_scan_upload_id: scan_upload_id.get(),
                            ingredients: parsed_ings,
                            instructions: parsed_insts,
                            tags,
                        };
                        create_action.dispatch(req);
                    }>
                        <div class="field">
                            <label for="title">"Título"</label>
                            <input
                                id="title"
                                type="text"
                                required
                                placeholder="Ej. Tortilla de patatas"
                                prop:value=title
                                on:input=move |ev| set_title.set(event_target_value(&ev))
                            />
                        </div>

                        <div class="field">
                            <label for="description">"Descripción"</label>
                            <textarea
                                id="description"
                                rows="2"
                                placeholder="Breve resumen del plato"
                                prop:value=description
                                on:input=move |ev| set_description.set(event_target_value(&ev))
                            />
                        </div>

                        <div class="form-grid-4">
                            <div class="field">
                                <label for="prep_time">"Prep (min)"</label>
                                <input
                                    id="prep_time"
                                    type="number"
                                    min="0"
                                    prop:value=prep_time
                                    on:input=move |ev| set_prep_time.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="cook_time">"Cocción (min)"</label>
                                <input
                                    id="cook_time"
                                    type="number"
                                    min="0"
                                    prop:value=cook_time
                                    on:input=move |ev| set_cook_time.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="servings">"Raciones"</label>
                                <input
                                    id="servings"
                                    type="number"
                                    min="1"
                                    prop:value=servings
                                    on:input=move |ev| set_servings.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="diff">"Dificultad"</label>
                                <select
                                    id="diff"
                                    prop:value=difficulty
                                    on:change=move |ev| set_difficulty.set(event_target_value(&ev))
                                >
                                    <option value="easy">"Fácil"</option>
                                    <option value="medium">"Media"</option>
                                    <option value="hard">"Difícil"</option>
                                </select>
                            </div>
                        </div>

                        <div class="form-grid-2">
                            <div class="field">
                                <label for="category">"Categoría"</label>
                                <input
                                    id="category"
                                    type="text"
                                    placeholder="Ej. Arroces"
                                    prop:value=category
                                    on:input=move |ev| set_category.set(event_target_value(&ev))
                                />
                            </div>
                            <div class="field">
                                <label for="cuisine">"Cocina"</label>
                                <input
                                    id="cuisine"
                                    type="text"
                                    placeholder="Ej. Española"
                                    prop:value=cuisine
                                    on:input=move |ev| set_cuisine.set(event_target_value(&ev))
                                />
                            </div>
                        </div>

                        <div class="field">
                            <label for="tags">"Etiquetas (separadas por coma)"</label>
                            <input
                                id="tags"
                                type="text"
                                placeholder="rápida, vegetariana, domingo"
                                prop:value=tags_input
                                on:input=move |ev| set_tags_input.set(event_target_value(&ev))
                            />
                        </div>

                        <div class="form-section">
                            <div class="row-actions" style="justify-content:space-between; margin-bottom:0.85rem;">
                                <h3>"Ingredientes"</h3>
                                <button
                                    type="button"
                                    class="btn btn-outline"
                                    on:click=move |_| set_ingredients.update(|v| v.push(IngredientRow::default()))
                                >
                                    "Añadir ingrediente"
                                </button>
                            </div>
                            {move || ingredients.get().into_iter().enumerate().map(|(idx, row)| {
                                view! {
                                    <div class="row-actions" style="margin-bottom:0.65rem;">
                                        <input
                                            type="text"
                                            placeholder="Ingrediente"
                                            class="inline-input"
                                            style="flex:2; min-width:180px;"
                                            prop:value=row.name
                                            on:input=move |ev| {
                                                let val = event_target_value(&ev);
                                                set_ingredients.update(|list| if let Some(item) = list.get_mut(idx) { item.name = val; });
                                            }
                                        />
                                        <input
                                            type="text"
                                            placeholder="Cant."
                                            class="inline-input tabular"
                                            style="width:84px;"
                                            prop:value=row.quantity
                                            on:input=move |ev| {
                                                let val = event_target_value(&ev);
                                                set_ingredients.update(|list| if let Some(item) = list.get_mut(idx) { item.quantity = val; });
                                            }
                                        />
                                        <input
                                            type="text"
                                            placeholder="Unidad"
                                            class="inline-input"
                                            style="width:92px;"
                                            prop:value=row.unit
                                            on:input=move |ev| {
                                                let val = event_target_value(&ev);
                                                set_ingredients.update(|list| if let Some(item) = list.get_mut(idx) { item.unit = val; });
                                            }
                                        />
                                    </div>
                                }
                            }).collect_view()}
                        </div>

                        <div class="form-section">
                            <div class="row-actions" style="justify-content:space-between; margin-bottom:0.85rem;">
                                <h3>"Pasos de preparación"</h3>
                                <button
                                    type="button"
                                    class="btn btn-outline"
                                    on:click=move |_| set_instructions.update(|v| v.push(InstructionRow::default()))
                                >
                                    "Añadir paso"
                                </button>
                            </div>
                            {move || instructions.get().into_iter().enumerate().map(|(idx, row)| {
                                view! {
                                    <div class="row-actions" style="margin-bottom:0.65rem;">
                                        <input
                                            type="text"
                                            placeholder=format!("Paso {}", idx + 1)
                                            class="inline-input"
                                            style="flex:3; min-width:220px;"
                                            prop:value=row.text
                                            on:input=move |ev| {
                                                let val = event_target_value(&ev);
                                                set_instructions.update(|list| if let Some(item) = list.get_mut(idx) { item.text = val; });
                                            }
                                        />
                                        <input
                                            type="number"
                                            placeholder="Min"
                                            class="inline-input tabular"
                                            style="width:88px;"
                                            prop:value=row.duration_minutes
                                            on:input=move |ev| {
                                                let val = event_target_value(&ev);
                                                set_instructions.update(|list| if let Some(item) = list.get_mut(idx) { item.duration_minutes = val; });
                                            }
                                        />
                                    </div>
                                }
                            }).collect_view()}
                        </div>

                        {move || error_msg.get().map(|err| view! { <p class="error-text">{err}</p> })}

                        <div class="form-section">
                            <button type="submit" class="btn">"Guardar receta"</button>
                        </div>
                    </form>
                </div>
            </div>
        </div>
    }
}
