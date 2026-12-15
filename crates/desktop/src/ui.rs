use crate::state::{difficulty_es, ActiveTab, DesktopStore};
use gpui::{div, prelude::*, px, rgb, Context, IntoElement, Render, SharedString, Window};

pub struct RecetarioDesktopApp {
    pub store: DesktopStore,
    pub rt: tokio::runtime::Runtime,
}

impl RecetarioDesktopApp {
    pub fn new() -> Self {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let mut store = DesktopStore::new();
        rt.block_on(async {
            store.sync_recipes().await;
            store.sync_shopping_list().await;
        });
        Self { store, rt }
    }

    fn sync_all(&mut self, cx: &mut Context<Self>) {
        self.rt.block_on(async {
            self.store.sync_recipes().await;
            self.store.sync_shopping_list().await;
        });
        cx.notify();
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let online_label = if self.store.offline_mode {
            "Sin conexión"
        } else {
            "En línea"
        };
        let badge_bg = if self.store.offline_mode {
            rgb(0xfee2e2)
        } else {
            rgb(0xdcfce7)
        };
        let badge_fg = if self.store.offline_mode {
            rgb(0x991b1b)
        } else {
            rgb(0x166534)
        };

        div()
            .w(px(230.0))
            .h_full()
            .bg(rgb(0xf5f2ed))
            .border_r_1()
            .border_color(rgb(0xe7e5e4))
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(0xc2410c))
                    .child("Recetario"),
            )
            .child(
                div()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(999.0))
                    .bg(badge_bg)
                    .text_color(badge_fg)
                    .text_xs()
                    .child(online_label),
            )
            .child(
                div()
                    .id("nav-recetas")
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(if self.store.active_tab == ActiveTab::Recetas {
                        rgb(0xffedd5)
                    } else {
                        rgb(0xffffff)
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.active_tab = ActiveTab::Recetas;
                        cx.notify();
                    }))
                    .child("📖 Recetas"),
            )
            .child(
                div()
                    .id("nav-compra")
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(if self.store.active_tab == ActiveTab::ListaCompra {
                        rgb(0xffedd5)
                    } else {
                        rgb(0xffffff)
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.store.active_tab = ActiveTab::ListaCompra;
                        cx.notify();
                    }))
                    .child("🛒 Lista de la compra"),
            )
            .child(
                div()
                    .id("btn-sync")
                    .mt(px(8.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(rgb(0xc2410c))
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sync_all(cx);
                    }))
                    .child("↻ Sincronizar"),
            )
    }

    fn render_recipes_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Recetas del hogar"),
            )
            .children(self.store.recipes.iter().enumerate().map(|(idx, r)| {
                let id = r.id.clone();
                let meta = format!(
                    "{} · ⏱️ {} min · 🍽️ {} raciones",
                    difficulty_es(r.difficulty),
                    r.prep_time + r.cook_time,
                    r.servings
                );
                div()
                    .id(("recipe-card", idx))
                    .p(px(14.0))
                    .rounded(px(10.0))
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(rgb(0xe7e5e4))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rt.block_on(this.store.open_recipe(&id));
                        cx.notify();
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(r.title.clone()),
                    )
                    .child(div().text_sm().text_color(rgb(0x6b7280)).child(r.description.clone()))
                    .child(div().text_xs().text_color(rgb(0x9a3412)).child(meta))
            }))
    }

    fn render_recipe_detail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(recipe) = &self.store.selected_recipe else {
            return div().child("Sin receta seleccionada");
        };

        let servings_label = format!("{} raciones", self.store.target_servings);
        let cook_btn_label = if self.store.cook_mode {
            "Salir del modo cocina"
        } else {
            "🍳 Modo cocina"
        };

        let mut root = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-back")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(rgb(0xffffff))
                            .border_1()
                            .border_color(rgb(0xe7e5e4))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.selected_recipe = None;
                                cx.notify();
                            }))
                            .child("← Volver"),
                    )
                    .child(
                        div()
                            .id("btn-cook-mode")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(rgb(0xffffff))
                            .border_1()
                            .border_color(rgb(0xe7e5e4))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.toggle_cook_mode();
                                cx.notify();
                            }))
                            .child(cook_btn_label),
                    )
                    .child(
                        div()
                            .id("btn-add-shop")
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(rgb(0xc2410c))
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.rt
                                    .block_on(this.store.add_selected_recipe_to_shopping_list());
                                cx.notify();
                            }))
                            .child("🛒 Añadir a la compra"),
                    ),
            )
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(recipe.title.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x6b7280))
                    .child(recipe.description.clone()),
            );

        if self.store.cook_mode && !recipe.instructions.is_empty() {
            let idx = self
                .store
                .cook_step
                .min(recipe.instructions.len().saturating_sub(1));
            let step = &recipe.instructions[idx];
            let step_header = match step.duration_minutes {
                Some(m) => format!("Paso {} de {} · ⏲️ {m} min", idx + 1, recipe.instructions.len()),
                None => format!("Paso {} de {}", idx + 1, recipe.instructions.len()),
            };
            root = root.child(
                div()
                    .p(px(16.0))
                    .rounded(px(10.0))
                    .bg(rgb(0xfffbeb))
                    .border_1()
                    .border_color(rgb(0xc2410c))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(div().text_xs().text_color(rgb(0x9a3412)).child(step_header))
                    .child(div().text_lg().child(step.text.clone()))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-prev-step")
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(0xffffff))
                                    .border_1()
                                    .border_color(rgb(0xe7e5e4))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.store.prev_step();
                                        cx.notify();
                                    }))
                                    .child("← Anterior"),
                            )
                            .child(
                                div()
                                    .id("btn-next-step")
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(0xc2410c))
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.store.next_step();
                                        cx.notify();
                                    }))
                                    .child("Siguiente →"),
                            ),
                    ),
            );
        }

        root = root
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("Ingredientes"),
                    )
                    .child(
                        div()
                            .id("btn-serv-dec")
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(rgb(0xffffff))
                            .border_1()
                            .border_color(rgb(0xe7e5e4))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.decrement_servings();
                                cx.notify();
                            }))
                            .child("−"),
                    )
                    .child(servings_label)
                    .child(
                        div()
                            .id("btn-serv-inc")
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(6.0))
                            .bg(rgb(0xffffff))
                            .border_1()
                            .border_color(rgb(0xe7e5e4))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.store.increment_servings();
                                cx.notify();
                            }))
                            .child("+"),
                    ),
            )
            .children(
                recipe
                    .ingredients
                    .iter()
                    .map(|ing| div().text_sm().child(format!("• {}", self.store.format_scaled_ingredient(ing)))),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Preparación"),
            )
            .children(recipe.instructions.iter().enumerate().map(|(i, s)| {
                div()
                    .text_sm()
                    .child(format!("{}. {}", i + 1, s.text))
            }));

        root
    }

    fn render_shopping_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child("Lista de la compra"),
            )
            .children(self.store.shopping_items.iter().enumerate().map(|(idx, item)| {
                let id = item.id.clone();
                let next_checked = !item.checked;
                let prefix = if item.checked { "☑ " } else { "☐ " };
                let qty = match (item.quantity, item.unit.as_str(), item.amount_text.as_str()) {
                    (Some(q), u, _) if !u.is_empty() => format!(" ({q} {u})"),
                    (Some(q), _, _) => format!(" ({q})"),
                    (None, _, a) if !a.is_empty() => format!(" ({a})"),
                    _ => String::new(),
                };
                let label: SharedString = format!("{prefix}{}{qty}", item.name).into();
                div()
                    .id(("shop-item", idx))
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(rgb(0xe7e5e4))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rt
                            .block_on(this.store.toggle_shopping_item(&id, next_checked));
                        cx.notify();
                    }))
                    .child(label)
            }))
    }
}

impl Default for RecetarioDesktopApp {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for RecetarioDesktopApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main_body = match self.store.active_tab {
            ActiveTab::Recetas => {
                if self.store.selected_recipe.is_some() {
                    self.render_recipe_detail(cx).into_any_element()
                } else {
                    self.render_recipes_list(cx).into_any_element()
                }
            }
            ActiveTab::ListaCompra => self.render_shopping_list(cx).into_any_element(),
        };

        div()
            .size_full()
            .bg(rgb(0xfaf8f5))
            .text_color(rgb(0x1c1917))
            .flex()
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .p(px(24.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .children(
                        self.store
                            .status_message
                            .as_ref()
                            .map(|msg| div().text_xs().text_color(rgb(0x6b7280)).child(msg.clone())),
                    )
                    .child(main_body),
            )
    }
}
