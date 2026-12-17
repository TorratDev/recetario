use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use recetario_core::{CreateRecipeRequest, Difficulty, NewIngredient, NewInstruction};

use crate::server_fns::create_recipe_fn;
use crate::use_auth_guard;

#[derive(Clone, Debug)]
struct IngredientRow {
    id: usize,
    name: RwSignal<String>,
    quantity: RwSignal<String>,
    unit: RwSignal<String>,
    amount_text: RwSignal<String>,
}

impl IngredientRow {
    fn new(id: usize) -> Self {
        Self {
            id,
            name: RwSignal::new(String::new()),
            quantity: RwSignal::new(String::new()),
            unit: RwSignal::new(String::new()),
            amount_text: RwSignal::new(String::new()),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn with_values(
        id: usize,
        name: String,
        quantity: String,
        unit: String,
        amount_text: String,
    ) -> Self {
        Self {
            id,
            name: RwSignal::new(name),
            quantity: RwSignal::new(quantity),
            unit: RwSignal::new(unit),
            amount_text: RwSignal::new(amount_text),
        }
    }
}

#[derive(Clone, Debug)]
struct InstructionRow {
    id: usize,
    text: RwSignal<String>,
    duration_minutes: RwSignal<String>,
}

impl InstructionRow {
    fn new(id: usize) -> Self {
        Self {
            id,
            text: RwSignal::new(String::new()),
            duration_minutes: RwSignal::new(String::new()),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn with_values(id: usize, text: String, duration_minutes: String) -> Self {
        Self {
            id,
            text: RwSignal::new(text),
            duration_minutes: RwSignal::new(duration_minutes),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
enum UploadState {
    Idle,
    Uploading { filename: String },
    Success { message: String },
    Error { message: String },
}

fn render_upload_status(state: UploadState, processing_text: &str) -> AnyView {
    match state {
        UploadState::Idle => view! { <span></span> }.into_any(),
        UploadState::Uploading { .. } => view! {
            <div class="ocr-status ocr-status--processing" role="status" aria-live="polite">
                <span class="ocr-spinner" aria-hidden="true"></span>
                <span>{processing_text.to_string()}</span>
            </div>
        }
        .into_any(),
        UploadState::Success { message } => view! {
            <div class="ocr-status ocr-status--success" role="status" aria-live="polite">
                <span class="ocr-status-icon" aria-hidden="true">"✓"</span>
                <span>{message}</span>
            </div>
        }
        .into_any(),
        UploadState::Error { message } => view! {
            <div class="ocr-status ocr-status--error" role="alert" aria-live="assertive">
                <span class="ocr-status-icon" aria-hidden="true">"!"</span>
                <span>{message}</span>
            </div>
        }
        .into_any(),
    }
}

#[cfg(target_arch = "wasm32")]
async fn format_http_upload_error(resp: gloo_net::http::Response, fallback_prefix: &str) -> String {
    use recetario_core::ApiErrorBody;

    let status = resp.status();
    if status == 401 {
        "Debes iniciar sesión para subir imágenes.".to_string()
    } else if status == 413 {
        "La imagen supera el límite de 10 MB.".to_string()
    } else {
        match resp.json::<ApiErrorBody>().await {
            Ok(err) if !err.details.is_empty() => err.details.join(" · "),
            Ok(err) if !err.message.trim().is_empty() => err.message,
            _ => format!("{fallback_prefix} (HTTP {status})."),
        }
    }
}

#[component]
pub fn RecipeFormPage() -> AnyView {
    use_auth_guard();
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
    let (image_url, set_image_url) = signal(Option::<String>::None);
    let (ocr_state, _set_ocr_state) = signal(UploadState::Idle);
    let (cover_state, _set_cover_state) = signal(UploadState::Idle);
    let (submitting, set_submitting) = signal(false);
    let (error_msg, set_error_msg) = signal(Option::<String>::None);

    let next_row_id = StoredValue::new(2_usize);
    let alloc_row_id = move || {
        let mut id = 0;
        next_row_id.update_value(|n| {
            id = *n;
            *n += 1;
        });
        id
    };

    let (ingredients, set_ingredients) = signal(vec![IngredientRow::new(0)]);
    let (instructions, set_instructions) = signal(vec![InstructionRow::new(1)]);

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
                Err(e) => {
                    set_submitting.set(false);
                    set_error_msg.set(Some(e.to_string()));
                }
            }
        }
    });

    #[cfg(target_arch = "wasm32")]
    let on_scan_file = move |ev: leptos::ev::Event| {
        use gloo_net::http::Request;
        use recetario_core::OcrRecipeDraftResponse;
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
            _set_ocr_state.set(UploadState::Error {
                message: "La imagen seleccionada está vacía.".to_string(),
            });
            input.set_value("");
            return;
        }

        let Ok(form) = FormData::new() else { return };
        let _ = form.append_with_blob("file", &file);

        _set_ocr_state.set(UploadState::Uploading { filename });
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
                            let rows = d
                                .ingredients
                                .into_iter()
                                .map(|i| {
                                    IngredientRow::with_values(
                                        alloc_row_id(),
                                        i.name,
                                        i.quantity.map(|q| q.to_string()).unwrap_or_default(),
                                        i.unit,
                                        i.amount_text,
                                    )
                                })
                                .collect();
                            set_ingredients.set(rows);
                        }
                        if !d.instructions.is_empty() {
                            let rows = d
                                .instructions
                                .into_iter()
                                .map(|s| {
                                    InstructionRow::with_values(
                                        alloc_row_id(),
                                        s.text,
                                        s.duration_minutes
                                            .map(|m| m.to_string())
                                            .unwrap_or_default(),
                                    )
                                })
                                .collect();
                            set_instructions.set(rows);
                        }
                        _set_ocr_state.set(UploadState::Success {
                            message: format!(
                                "Imagen procesada correctamente ({ing_count} ingredientes, {step_count} pasos). Revisa los datos y pulsa Guardar receta."
                            ),
                        });
                    }
                    Err(e) => _set_ocr_state.set(UploadState::Error {
                        message: format!("Error al leer respuesta OCR: {e}"),
                    }),
                },
                Ok(r) => {
                    let message = format_http_upload_error(r, "Error del servicio OCR").await;
                    _set_ocr_state.set(UploadState::Error { message });
                }
                Err(e) => _set_ocr_state.set(UploadState::Error {
                    message: format!("Error de red al procesar la imagen: {e}"),
                }),
            }
            input.set_value("");
        });
    };

    #[cfg(not(target_arch = "wasm32"))]
    let on_scan_file = move |_: leptos::ev::Event| {};

    #[cfg(target_arch = "wasm32")]
    let on_cover_file = move |ev: leptos::ev::Event| {
        use gloo_net::http::Request;
        use recetario_core::UploadInfo;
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
            _set_cover_state.set(UploadState::Error {
                message: "La imagen seleccionada está vacía.".to_string(),
            });
            input.set_value("");
            return;
        }

        let Ok(form) = FormData::new() else { return };
        let _ = form.append_with_blob("file", &file);

        _set_cover_state.set(UploadState::Uploading { filename });
        set_error_msg.set(None);

        wasm_bindgen_futures::spawn_local(async move {
            let resp = Request::post("/api/v1/uploads")
                .body(form)
                .expect("valid form body")
                .send()
                .await;

            match resp {
                Ok(r) if r.ok() => match r.json::<UploadInfo>().await {
                    Ok(info) => {
                        set_image_url.set(Some(info.url));
                        _set_cover_state.set(UploadState::Success {
                            message: "Imagen subida correctamente.".to_string(),
                        });
                    }
                    Err(e) => _set_cover_state.set(UploadState::Error {
                        message: format!("Error al leer respuesta de subida: {e}"),
                    }),
                },
                Ok(r) => {
                    let message = format_http_upload_error(r, "Error al subir la imagen").await;
                    _set_cover_state.set(UploadState::Error { message });
                }
                Err(e) => _set_cover_state.set(UploadState::Error {
                    message: format!("Error de red al subir la imagen: {e}"),
                }),
            }
            input.set_value("");
        });
    };

    #[cfg(not(target_arch = "wasm32"))]
    let on_cover_file = move |_: leptos::ev::Event| {};

    let is_uploading = move || {
        matches!(ocr_state.get(), UploadState::Uploading { .. })
            || matches!(cover_state.get(), UploadState::Uploading { .. })
    };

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
                        aria-busy=move || matches!(ocr_state.get(), UploadState::Uploading { .. })
                    >
                        <h2>"Digitalizar receta manuscrita"</h2>
                        <p class="muted prose" style="margin:0 0 1rem;">
                            "Sube una foto de una receta escrita a mano. El modelo local extraerá los ingredientes y pasos para que los revises."
                        </p>
                        <div class="file-picker">
                            <input
                                id="ocr-file-input"
                                class="file-picker-input"
                                type="file"
                                accept="image/*"
                                prop:disabled=move || matches!(ocr_state.get(), UploadState::Uploading { .. })
                                on:change=on_scan_file
                            />
                            <label for="ocr-file-input" class="btn file-picker-btn">
                                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                    <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
                                    <polyline points="17 8 12 3 7 8"/>
                                    <line x1="12" y1="3" x2="12" y2="15"/>
                                </svg>
                                <span>
                                    {move || if matches!(ocr_state.get(), UploadState::Uploading { .. }) {
                                        "Procesando imagen..."
                                    } else {
                                        "Subir foto manuscrita"
                                    }}
                                </span>
                            </label>
                            <span class="file-picker-hint">"JPG, PNG o WebP"</span>
                        </div>
                        {move || {
                            let state = ocr_state.get();
                            let msg = match &state {
                                UploadState::Uploading { filename } => {
                                    format!("Subiendo y procesando «{filename}»...")
                                }
                                _ => String::new(),
                            };
                            render_upload_status(state, &msg)
                        }}
                    </div>

                    <div
                        class="upload-zone"
                        id="cover-upload-zone"
                        aria-busy=move || matches!(cover_state.get(), UploadState::Uploading { .. })
                    >
                        <h2>"Foto de la receta"</h2>
                        <p class="muted prose" style="margin:0 0 1rem;">
                            "Opcional. Sube una foto del plato terminado para mostrarla en la tarjeta y en el detalle."
                        </p>
                        <div class="file-picker">
                            <input
                                id="cover-file-input"
                                class="file-picker-input"
                                type="file"
                                accept="image/*"
                                prop:disabled=move || matches!(cover_state.get(), UploadState::Uploading { .. })
                                on:change=on_cover_file
                            />
                            <label for="cover-file-input" class="btn btn-outline file-picker-btn file-picker-btn--secondary">
                                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                    <rect x="3" y="3" width="18" height="18" rx="2" ry="2"/>
                                    <circle cx="8.5" cy="8.5" r="1.5"/>
                                    <polyline points="21 15 16 10 5 21"/>
                                </svg>
                                <span>
                                    {move || if matches!(cover_state.get(), UploadState::Uploading { .. }) {
                                        "Subiendo foto..."
                                    } else if image_url.get().is_some() {
                                        "Cambiar foto"
                                    } else {
                                        "Seleccionar foto"
                                    }}
                                </span>
                            </label>
                            <span class="file-picker-hint">"JPG, PNG o WebP"</span>
                        </div>
                        {move || {
                            let state = cover_state.get();
                            let msg = match &state {
                                UploadState::Uploading { filename } => {
                                    format!("Subiendo «{filename}»...")
                                }
                                _ => String::new(),
                            };
                            render_upload_status(state, &msg)
                        }}
                        {move || image_url.get().map(|url| view! {
                            <div class="upload-preview">
                                <img src=url alt="Vista previa de la receta" class="upload-preview-img"/>
                                <button
                                    type="button"
                                    class="btn btn-outline"
                                    on:click=move |_| {
                                        set_image_url.set(None);
                                        _set_cover_state.set(UploadState::Idle);
                                    }
                                >
                                    "Quitar foto"
                                </button>
                            </div>
                        })}
                    </div>

                    <form on:submit=move |ev| {
                        ev.prevent_default();
                        if submitting.get_untracked() || is_uploading() {
                            return;
                        }
                        set_error_msg.set(None);
                        set_submitting.set(true);

                        let parsed_ings = ingredients
                            .get_untracked()
                            .into_iter()
                            .filter(|r| !r.name.get_untracked().trim().is_empty())
                            .map(|r| NewIngredient {
                                name: r.name.get_untracked(),
                                quantity: r.quantity.get_untracked().trim().parse::<f64>().ok(),
                                unit: r.unit.get_untracked(),
                                amount_text: r.amount_text.get_untracked(),
                                notes: None,
                            })
                            .collect();

                        let parsed_insts = instructions
                            .get_untracked()
                            .into_iter()
                            .filter(|r| !r.text.get_untracked().trim().is_empty())
                            .map(|r| NewInstruction {
                                text: r.text.get_untracked(),
                                duration_minutes: r
                                    .duration_minutes
                                    .get_untracked()
                                    .trim()
                                    .parse::<i32>()
                                    .ok(),
                                temperature: None,
                            })
                            .collect();

                        let tags = tags_input
                            .get_untracked()
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();

                        let req = CreateRecipeRequest {
                            title: title.get_untracked(),
                            description: description.get_untracked(),
                            prep_time: prep_time.get_untracked().trim().parse().unwrap_or(0),
                            cook_time: cook_time.get_untracked().trim().parse().unwrap_or(0),
                            servings: servings.get_untracked().trim().parse().unwrap_or(1).max(1),
                            difficulty: Difficulty::parse(&difficulty.get_untracked())
                                .unwrap_or(Difficulty::Medium),
                            category: category.get_untracked(),
                            cuisine: cuisine.get_untracked(),
                            image_url: image_url.get_untracked(),
                            source_scan_upload_id: scan_upload_id.get_untracked(),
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
                                    on:click=move |_| {
                                        let id = alloc_row_id();
                                        set_ingredients.update(|v| v.push(IngredientRow::new(id)));
                                    }
                                >
                                    "Añadir ingrediente"
                                </button>
                            </div>
                            <For
                                each=move || ingredients.get()
                                key=|row| row.id
                                children=move |row| {
                                    view! {
                                        <div class="row-actions" style="margin-bottom:0.65rem;">
                                            <input
                                                type="text"
                                                placeholder="Ingrediente"
                                                class="inline-input"
                                                style="flex:2; min-width:180px;"
                                                prop:value=move || row.name.get()
                                                on:input=move |ev| row.name.set(event_target_value(&ev))
                                            />
                                            <input
                                                type="text"
                                                placeholder="Cant."
                                                class="inline-input tabular"
                                                style="width:84px;"
                                                prop:value=move || row.quantity.get()
                                                on:input=move |ev| row.quantity.set(event_target_value(&ev))
                                            />
                                            <input
                                                type="text"
                                                placeholder="Unidad"
                                                class="inline-input"
                                                style="width:92px;"
                                                prop:value=move || row.unit.get()
                                                on:input=move |ev| row.unit.set(event_target_value(&ev))
                                            />
                                        </div>
                                    }
                                }
                            />
                        </div>

                        <div class="form-section">
                            <div class="row-actions" style="justify-content:space-between; margin-bottom:0.85rem;">
                                <h3>"Pasos de preparación"</h3>
                                <button
                                    type="button"
                                    class="btn btn-outline"
                                    on:click=move |_| {
                                        let id = alloc_row_id();
                                        set_instructions.update(|v| v.push(InstructionRow::new(id)));
                                    }
                                >
                                    "Añadir paso"
                                </button>
                            </div>
                            <For
                                each=move || instructions.get()
                                key=|row| row.id
                                children=move |row| {
                                    view! {
                                        <div class="row-actions" style="margin-bottom:0.65rem;">
                                            <input
                                                type="text"
                                                placeholder="Describe este paso"
                                                class="inline-input"
                                                style="flex:3; min-width:220px;"
                                                prop:value=move || row.text.get()
                                                on:input=move |ev| row.text.set(event_target_value(&ev))
                                            />
                                            <input
                                                type="number"
                                                placeholder="Min"
                                                class="inline-input tabular"
                                                style="width:88px;"
                                                prop:value=move || row.duration_minutes.get()
                                                on:input=move |ev| row.duration_minutes.set(event_target_value(&ev))
                                            />
                                        </div>
                                    }
                                }
                            />
                        </div>

                        {move || error_msg.get().map(|err| view! {
                            <div class="auth-alert" role="alert">{err}</div>
                        })}

                        <div class="form-section">
                            <button
                                type="submit"
                                class="btn"
                                prop:disabled=move || submitting.get() || is_uploading()
                            >
                                {move || {
                                    if submitting.get() {
                                        "Guardando..."
                                    } else if is_uploading() {
                                        "Esperando subida de imagen..."
                                    } else {
                                        "Guardar receta"
                                    }
                                }}
                            </button>
                        </div>
                    </form>
                </div>
            </div>
        </div>
    }
    .into_any()
}
