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
pub fn HomePage() -> AnyView {
    let recent = Resource::new(|| (), |_| list_recipes_fn(None, None));
    let current_user = expect_context::<CurrentUserResource>().0;

    view! {
        <section class="hero-stage">
            <img
                src="/assets/hero-kitchen.png"
                alt="Mesa de cocina con tomates maduros, pan artesanal, aceite de oliva y hierbas frescas"
                class="hero-bg"
            />
            <div class="hero-scrim" aria-hidden="true"></div>
            <div class="container hero-inner">
                <div class="hero-content">
                    <h1>"Tu recetario familiar, siempre a mano."</h1>
                    <p>
                        "Guarda recetas de casa, digitaliza notas manuscritas con IA local y organiza tu compra sin esfuerzo."
                    </p>
                    <A href="/recipes" attr:class="btn btn-bright">"Explorar recetas"</A>
                </div>
            </div>
        </section>

        <section class="home-section">
            <div class="container">
                <div class="section-head">
                    <h2>"Recetas recientes"</h2>
                    <A href="/recipes" attr:class="text-link">"Ver todas"</A>
                </div>

                <Suspense fallback=move || view! { <p class="muted">"Cargando recetas..."</p> }>
                    {move || {
                        recent.get().map(|res| match res {
                            Ok(items) if items.is_empty() => view! {
                                <div class="surface-panel">
                                    <p class="muted prose" style="margin:0 0 1.25rem;">
                                        "Todavía no hay recetas guardadas. Crea la primera o digitaliza una nota escrita a mano."
                                    </p>
                                    <Suspense fallback=|| ()>
                                        {move || match current_user.get() {
                                            Some(Ok(Some(_))) => view! {
                                                <A href="/recipes/new" attr:class="btn">"Crear primera receta"</A>
                                            }.into_any(),
                                            _ => ().into_any(),
                                        }}
                                    </Suspense>
                                </div>
                            }.into_any(),
                            Ok(items) => {
                                let mut iter = items.into_iter().take(6);
                                let lead = iter.next();
                                let rest: Vec<_> = iter.collect();
                                view! {
                                    <div>
                                        {lead.map(|r| {
                                            let href = format!("/recipes/{}", r.id);
                                            let total_min = r.prep_time + r.cook_time;
                                            let cat = if r.category.is_empty() {
                                                String::from("Cocina casera")
                                            } else {
                                                r.category.clone()
                                            };
                                            let meta = format!("{} · {}", difficulty_label(r.difficulty), cat);
                                            let stats = format!("{total_min} min · {} raciones", r.servings);
                                            let img_view = match r.image_url {
                                                Some(url) => view! {
                                                    <img src=url alt=r.title.clone() />
                                                }.into_any(),
                                                None => view! {
                                                    <div class="recipe-lead-placeholder">{cat}</div>
                                                }.into_any(),
                                            };
                                            view! {
                                                <A href=href attr:class="recipe-lead">
                                                    <div class="recipe-lead-media">
                                                        {img_view}
                                                    </div>
                                                    <div class="recipe-lead-body">
                                                        <span class="meta-line">{meta}</span>
                                                        <h3>{r.title}</h3>
                                                        <p class="muted prose" style="margin:0;">{r.description}</p>
                                                        <span class="text-sm muted tabular">{stats}</span>
                                                    </div>
                                                </A>
                                            }
                                        })}
                                        {(!rest.is_empty()).then(|| view! {
                                            <div class="recipe-grid">
                                                {rest.into_iter().map(|r| {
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
                                        })}
                                    </div>
                                }.into_any()
                            }
                            Err(e) => view! {
                                <p class="error-text">{format!("Error al cargar recetas: {e}")}</p>
                            }.into_any(),
                        })
                    }}
                </Suspense>
            </div>
        </section>

        <section class="craft-band">
            <div class="container craft-grid">
                <div>
                    <h2>"Hecho para cocinar sin fricción"</h2>
                    <div class="craft-list">
                        <div class="craft-item">
                            <h3>"Digitaliza notas escritas a mano"</h3>
                            <p>"Fotografía una receta de cuaderno y obtén ingredientes y pasos listos para revisar en segundos."</p>
                        </div>
                        <div class="craft-item">
                            <h3>"Escala raciones al instante"</h3>
                            <p>"Ajusta el número de comensales y recalcula cada ingrediente automáticamente antes de empezar."</p>
                        </div>
                        <div class="craft-item">
                            <h3>"Cocina paso a paso sin distracciones"</h3>
                            <p>"Activa el modo cocina para leer cada instrucción en formato amplio mientras preparas el plato."</p>
                        </div>
                    </div>
                    <Suspense fallback=|| ()>
                        {move || match current_user.get() {
                            Some(Ok(Some(_))) => view! {
                                <A href="/recipes/new" attr:class="btn btn-bright">"Añadir una receta"</A>
                            }.into_any(),
                            _ => ().into_any(),
                        }}
                    </Suspense>
                </div>
                <img
                    src="/assets/notebook-craft.png"
                    alt="Cuaderno de recetas abierto con notas manuscritas junto a romero fresco y cuchara de madera"
                    class="craft-photo"
                />
            </div>
        </section>
    }
    .into_any()
}
