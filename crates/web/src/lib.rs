#![recursion_limit = "256"]

pub mod pages;
pub mod server_fns;

use leptos::prelude::*;
use leptos_meta::{MetaTags, Title, provide_meta_context};
use leptos_router::{
    components::{A, Route, Router, Routes},
    hooks::use_location,
    path,
};
use recetario_core::UserPublic;

use pages::{
    auth::{LoginPage, RegisterPage},
    collection_detail::CollectionDetailPage,
    collections::CollectionsPage,
    home::HomePage,
    recipe_detail::RecipeDetailPage,
    recipe_form::RecipeFormPage,
    recipes::RecipesPage,
    shopping_list::ShoppingListPage,
};
use server_fns::get_current_user;

#[derive(Clone, Copy)]
pub struct CurrentUserResource(pub Resource<Result<Option<UserPublic>, ServerFnError>>);

pub fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

pub fn use_auth_guard() {
    let current_user = expect_context::<CurrentUserResource>().0;
    Effect::new(move |_| {
        if let Some(Ok(None)) = current_user.get() {
            #[cfg(target_arch = "wasm32")]
            if let Some(win) = web_sys::window() {
                let loc = win.location();
                let path = loc.pathname().unwrap_or_default();
                let search = loc.search().unwrap_or_default();
                let next = format!("{path}{search}");
                let target = format!("/login?next={}", encode_query_component(&next));
                let _ = loc.set_href(&target);
            }
        }
    });
}

const APP_CSS: &str = r#"
:root {
  --bg: #F7F8F5;
  --surface: #FFFFFF;
  --surface-subtle: #EDF0EA;
  --ink-deep: #14261C;
  --ink-deep-surface: #1D3427;
  --text: #131C17;
  --muted: #4E5E55;
  --text-on-dark: #F4F6F1;
  --muted-on-dark: #B9C7BE;
  --accent: #1D6B4A;
  --accent-hover: #145238;
  --accent-bright: #D9F07A;
  --accent-bright-hover: #CBE85B;
  --border: #D9E0D7;
  --border-dark: rgba(244, 246, 241, 0.16);
  --danger: #B42318;
  --danger-hover: #912018;
  --success: #166534;
  --radius: 10px;

  --font-display: 'Bricolage Grotesque', system-ui, -apple-system, sans-serif;
  --font-body: 'Plus Jakarta Sans', system-ui, -apple-system, sans-serif;

  --text-heading: clamp(1.5rem, 2.2vw, 1.875rem);
  --text-body: 1rem;
  --text-sm: 0.875rem;
}

*, *::before, *::after {
  box-sizing: border-box;
}

html {
  -webkit-text-size-adjust: 100%;
}

body {
  margin: 0;
  font-family: var(--font-body);
  font-size: var(--text-body);
  background: var(--bg);
  color: var(--text);
  line-height: 1.55;
  overflow-x: hidden;
}

a {
  color: inherit;
  text-decoration: none;
}

img {
  display: block;
  max-width: 100%;
}

h1, h2, h3 {
  font-family: var(--font-display);
  letter-spacing: -0.025em;
  color: var(--text);
  margin: 0;
}

h2 {
  font-size: var(--text-heading);
  font-weight: 700;
  line-height: 1.15;
}

h3 {
  font-size: var(--text-body);
  font-weight: 700;
  line-height: 1.3;
}

p, li {
  font-size: var(--text-body);
}

.prose {
  max-width: 65ch;
}

.tabular {
  font-variant-numeric: tabular-nums;
}

:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.container {
  max-width: 1180px;
  margin: 0 auto;
  padding: 0 1.5rem;
}

/* Header */
.site-header {
  position: sticky;
  top: 0;
  z-index: 40;
  background: rgba(247, 248, 245, 0.94);
  backdrop-filter: blur(12px);
  border-bottom: 1px solid var(--border);
  color: var(--text);
  transition: background-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              border-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              color 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.site-header--hero {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  background: transparent;
  backdrop-filter: none;
  border-bottom-color: transparent;
  color: var(--text-on-dark);
}

.site-header--hero.is-scrolled {
  background: rgba(20, 38, 28, 0.94);
  backdrop-filter: blur(12px);
  border-bottom-color: var(--border-dark);
}

.header-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1.25rem;
  min-height: 68px;
  flex-wrap: wrap;
  padding-top: 0.65rem;
  padding-bottom: 0.65rem;
}

.brand {
  font-family: var(--font-display);
  font-weight: 800;
  font-size: 1.5rem;
  letter-spacing: -0.035em;
  color: var(--accent);
  line-height: 1;
}

.site-header--hero .brand {
  color: var(--text-on-dark);
}

.nav-links {
  display: flex;
  align-items: center;
  gap: 1.35rem;
  font-size: var(--text-sm);
  font-weight: 500;
  flex-wrap: wrap;
}

.nav-links a {
  transition: color 160ms cubic-bezier(0.22, 1, 0.36, 1),
              opacity 160ms cubic-bezier(0.22, 1, 0.36, 1);
}

.nav-links a:hover {
  color: var(--accent);
}

.site-header--hero .nav-links a:hover {
  color: var(--accent-bright);
}

.nav-auth {
  display: inline-flex;
  align-items: center;
  padding: 0.45rem 0.95rem;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: transparent;
  color: inherit;
  font-family: inherit;
  font-size: var(--text-sm);
  font-weight: 600;
  cursor: pointer;
  transition: background-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              border-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              color 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.nav-user {
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--muted);
}

.site-header--hero .nav-user {
  color: rgba(244, 246, 241, 0.85);
}

.nav-auth:hover {
  background: var(--surface-subtle);
  border-color: var(--accent);
  color: var(--text);
}

.site-header--hero .nav-auth {
  border-color: rgba(244, 246, 241, 0.36);
  color: var(--text-on-dark);
}

.site-header--hero .nav-auth:hover {
  background: rgba(244, 246, 241, 0.12);
  border-color: var(--accent-bright);
  color: var(--text-on-dark);
}

/* Buttons */
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.45rem;
  padding: 0.65rem 1.25rem;
  border-radius: 999px;
  border: 1px solid transparent;
  font-family: var(--font-body);
  font-size: var(--text-body);
  font-weight: 600;
  line-height: 1.2;
  cursor: pointer;
  background: var(--accent);
  color: #FFFFFF;
  transition: background-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              border-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              transform 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.btn:hover {
  background: var(--accent-hover);
  transform: translateY(-1px);
}

.btn:active {
  transform: translateY(0);
}

.btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
  transform: none;
}

.btn-bright {
  background: var(--accent-bright);
  color: var(--ink-deep);
}

.btn-bright:hover {
  background: var(--accent-bright-hover);
  color: var(--ink-deep);
}

.btn-outline {
  background: transparent;
  color: var(--text);
  border-color: var(--border);
}

.btn-outline:hover {
  background: var(--surface-subtle);
  border-color: var(--text);
}

.btn-dark-outline {
  background: transparent;
  color: var(--text-on-dark);
  border-color: rgba(244, 246, 241, 0.3);
}

.btn-dark-outline:hover {
  background: rgba(244, 246, 241, 0.1);
  border-color: var(--text-on-dark);
}

.btn-danger {
  background: var(--danger);
  color: #FFFFFF;
}

.btn-danger:hover {
  background: var(--danger-hover);
}

/* Main & Inner Page Shell */
.main-content {
  min-height: calc(100vh - 130px);
}

.page-shell {
  padding: 2.5rem 0 4.5rem;
}

.page-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
  padding-bottom: 1.5rem;
  margin-bottom: 2rem;
  border-bottom: 1px solid var(--border);
}

.page-head h1 {
  font-size: var(--text-heading);
  font-weight: 800;
  line-height: 1.1;
}

.section-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
  margin-bottom: 1.75rem;
}

.text-link {
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--accent);
  border-bottom: 1px solid transparent;
  transition: border-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
              color 160ms cubic-bezier(0.22, 1, 0.36, 1);
}

.text-link:hover {
  border-bottom-color: var(--accent);
}

/* Hero Stage on / */
.hero-stage {
  position: relative;
  min-height: min(90dvh, 820px);
  display: flex;
  align-items: flex-end;
  background: var(--ink-deep);
  color: var(--text-on-dark);
  overflow: hidden;
  padding: 7.5rem 0 4.5rem;
}

.hero-bg {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: center;
  z-index: 0;
}

.hero-scrim {
  position: absolute;
  inset: 0;
  z-index: 1;
  background:
    linear-gradient(180deg, rgba(20, 38, 28, 0.56) 0%, rgba(20, 38, 28, 0.08) 32%, rgba(20, 38, 28, 0.72) 100%),
    linear-gradient(90deg, rgba(20, 38, 28, 0.9) 0%, rgba(20, 38, 28, 0.62) 50%, rgba(20, 38, 28, 0.14) 100%);
}

.hero-inner {
  position: relative;
  z-index: 2;
  width: 100%;
}

.hero-content {
  max-width: 720px;
  animation: heroRise 520ms cubic-bezier(0.22, 1, 0.36, 1) both;
}

.hero-content h1 {
  font-size: clamp(2.9rem, 6.4vw, 5.5rem);
  font-weight: 800;
  line-height: 0.96;
  letter-spacing: -0.04em;
  color: var(--text-on-dark);
  margin-bottom: 1.25rem;
}

.hero-content p {
  color: var(--muted-on-dark);
  max-width: 52ch;
  margin: 0 0 2rem;
}

@keyframes heroRise {
  from {
    opacity: 0;
    transform: translateY(14px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

/* Home Sections */
.home-section {
  padding: 4.5rem 0;
}

.recipe-lead {
  display: grid;
  grid-template-columns: 1.15fr 1fr;
  gap: 2rem;
  align-items: center;
  background: var(--surface-subtle);
  border-radius: var(--radius);
  padding: 2rem;
  margin-bottom: 2rem;
  transition: transform 200ms cubic-bezier(0.22, 1, 0.36, 1),
              background-color 200ms cubic-bezier(0.22, 1, 0.36, 1);
}

.recipe-lead:hover {
  transform: translateY(-2px);
  background: #E5EAE2;
}

.recipe-lead-media {
  aspect-ratio: 16 / 10;
  border-radius: calc(var(--radius) - 2px);
  overflow: hidden;
  background: var(--ink-deep);
}

.recipe-lead-media img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.recipe-lead-placeholder {
  width: 100%;
  height: 100%;
  background: linear-gradient(135deg, #14261C 0%, #244332 100%);
  display: flex;
  align-items: flex-end;
  padding: 1.5rem;
  color: var(--accent-bright);
  font-family: var(--font-display);
  font-size: var(--text-heading);
  font-weight: 700;
}

.recipe-lead-body {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.recipe-lead-body h3 {
  font-size: var(--text-heading);
  line-height: 1.15;
}

.recipe-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
  gap: 1.5rem;
}

.recipe-item {
  display: flex;
  flex-direction: column;
  gap: 0.65rem;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1.5rem;
  transition: border-color 180ms cubic-bezier(0.22, 1, 0.36, 1),
              transform 180ms cubic-bezier(0.22, 1, 0.36, 1);
}

.recipe-item:hover {
  border-color: var(--accent);
  transform: translateY(-2px);
}

.recipe-item-thumb {
  width: 100%;
  aspect-ratio: 16 / 10;
  object-fit: cover;
  border-radius: 6px;
  margin-bottom: 0.35rem;
}

.meta-line {
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--accent);
}

.recipe-item p {
  margin: 0;
  color: var(--muted);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.recipe-item-foot {
  margin-top: auto;
  padding-top: 0.75rem;
  border-top: 1px solid var(--border);
  font-size: var(--text-sm);
  color: var(--muted);
}

.recipe-item-link {
  display: flex;
  flex-direction: column;
  gap: 0.65rem;
  flex: 1;
}

.recipe-item-foot-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
}

.btn-sm {
  padding: 0.32rem 0.75rem;
  font-size: var(--text-sm);
}

.collection-picker {
  margin-bottom: 2rem;
}

.collection-picker-list {
  display: flex;
  flex-direction: column;
  gap: 0.55rem;
}

.collection-picker-item {
  display: flex;
  align-items: center;
  gap: 0.65rem;
  padding: 0.55rem 0.85rem;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 8px;
  cursor: pointer;
}

.collection-picker-item input[type="checkbox"] {
  width: 16px;
  height: 16px;
  accent-color: var(--accent);
}

.collection-picker-item span:nth-child(2) {
  font-weight: 600;
  flex: 1;
}

/* Dark Botanical Craft Band */
.craft-band {
  background: var(--ink-deep);
  color: var(--text-on-dark);
  padding: 5rem 0;
}

.craft-band h2 {
  color: var(--text-on-dark);
  margin-bottom: 2rem;
}

.craft-grid {
  display: grid;
  grid-template-columns: 1.05fr 1fr;
  gap: 3.5rem;
  align-items: center;
}

.craft-list {
  display: flex;
  flex-direction: column;
  margin-bottom: 2rem;
}

.craft-item {
  padding: 1.25rem 0;
  border-top: 1px solid var(--border-dark);
}

.craft-item:last-child {
  border-bottom: 1px solid var(--border-dark);
}

.craft-item h3 {
  color: var(--accent-bright);
  margin-bottom: 0.35rem;
}

.craft-item p {
  margin: 0;
  color: var(--muted-on-dark);
  max-width: 52ch;
}

.craft-photo {
  width: 100%;
  aspect-ratio: 3 / 2;
  object-fit: cover;
  border-radius: var(--radius);
}

/* Filter Bar & Segmented Control */
.filter-bar {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 1.25rem;
  flex-wrap: wrap;
  background: var(--surface-subtle);
  border-radius: var(--radius);
  padding: 1.25rem;
  margin-bottom: 2rem;
}

.segmented-control {
  display: inline-flex;
  border: 1px solid var(--border);
  border-radius: 999px;
  background: var(--surface);
  padding: 0.2rem;
  gap: 0.15rem;
  margin: 0;
}

.segmented-option {
  position: relative;
  display: inline-flex;
  align-items: center;
  cursor: pointer;
}

.segmented-option input {
  position: absolute;
  opacity: 0;
  pointer-events: none;
}

.segmented-option span {
  padding: 0.42rem 0.95rem;
  border-radius: 999px;
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--muted);
  transition: background-color 160ms cubic-bezier(0.22, 1, 0.36, 1),
              color 160ms cubic-bezier(0.22, 1, 0.36, 1);
}

.segmented-option input:checked + span {
  background: var(--ink-deep);
  color: var(--text-on-dark);
}

.segmented-option input:focus-visible + span {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

/* Recipe Detail */
.recipe-header {
  padding-bottom: 2rem;
  margin-bottom: 2rem;
  border-bottom: 1px solid var(--border);
}

.recipe-header-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
  margin-bottom: 0.85rem;
}

.recipe-header h1 {
  font-size: clamp(2rem, 4vw, 3rem);
  font-weight: 800;
  line-height: 1.08;
  letter-spacing: -0.03em;
  margin-bottom: 0.75rem;
}

.recipe-meta-strip {
  display: flex;
  flex-wrap: wrap;
  gap: 1.5rem;
  margin-top: 1.15rem;
  font-size: var(--text-sm);
  color: var(--muted);
}

.cook-stage {
  background: var(--ink-deep);
  color: var(--text-on-dark);
  border-radius: var(--radius);
  padding: 2.25rem;
  margin-bottom: 2.25rem;
}

.cook-stage-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  margin-bottom: 1.25rem;
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--accent-bright);
}

.cook-stage-text {
  font-family: var(--font-display);
  font-size: var(--text-heading);
  font-weight: 600;
  line-height: 1.3;
  max-width: 48ch;
  margin: 0 0 1.75rem;
}

.recipe-sheet {
  display: grid;
  grid-template-columns: 1fr 1.55fr;
  gap: 2.5rem;
  align-items: start;
}

.ingredients-panel {
  background: var(--surface-subtle);
  border-radius: var(--radius);
  padding: 1.75rem;
  position: sticky;
  top: 5.5rem;
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
  margin-bottom: 1.25rem;
}

.stepper {
  display: inline-flex;
  align-items: center;
  gap: 0.5rem;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 999px;
  padding: 0.2rem 0.45rem;
  font-size: var(--text-sm);
  font-weight: 600;
}

.stepper-btn {
  width: 28px;
  height: 28px;
  border-radius: 999px;
  border: none;
  background: transparent;
  color: var(--text);
  font-weight: 700;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: background-color 140ms cubic-bezier(0.22, 1, 0.36, 1);
}

.stepper-btn:hover {
  background: var(--surface-subtle);
}

.ingredient-list {
  list-style: none;
  padding: 0;
  margin: 0 0 1.5rem;
}

.ingredient-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 1rem;
  padding: 0.65rem 0;
  border-bottom: 1px solid var(--border);
}

.ingredient-row:last-child {
  border-bottom: none;
}

.ingredient-qty {
  font-weight: 700;
  color: var(--accent);
  white-space: nowrap;
}

.ingredient-row--selectable {
  cursor: pointer;
}

.ingredient-row-main {
  display: inline-flex;
  align-items: center;
  gap: 0.65rem;
}

.ingredient-check {
  width: 17px;
  height: 17px;
  accent-color: var(--accent);
  cursor: pointer;
  flex-shrink: 0;
}

.shop-picker-controls {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.shop-picker-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  font-size: var(--text-sm);
  color: var(--muted);
}

.text-btn {
  background: none;
  border: none;
  padding: 0;
  font: inherit;
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--accent);
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 2px;
}

.text-btn:hover {
  color: var(--accent-hover);
}

.shop-picker-actions {
  display: flex;
  gap: 0.65rem;
}

.shop-picker-actions .btn:first-child {
  flex: 1;
}

.instructions-panel h2 {
  margin-bottom: 1.25rem;
}

.instruction-list {
  list-style: none;
  padding: 0;
  margin: 0;
}

.instruction-step {
  display: grid;
  grid-template-columns: 2.25rem 1fr;
  gap: 1rem;
  padding: 1.15rem 0;
  border-bottom: 1px solid var(--border);
}

.instruction-step:first-child {
  border-top: 1px solid var(--border);
}

.step-num {
  font-family: var(--font-display);
  font-weight: 800;
  color: var(--accent);
}

.step-dur {
  display: inline-block;
  margin-top: 0.4rem;
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--muted);
}

/* Forms & Panels */
.surface-panel {
  background: var(--surface-subtle);
  border-radius: var(--radius);
  padding: 1.5rem;
  margin-bottom: 2rem;
}

.form-sheet {
  max-width: 740px;
  margin: 0 auto;
}

.auth-sheet {
  max-width: 440px;
  margin: 2rem auto;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 2rem;
}

.ocr-zone,
.upload-zone {
  background: var(--surface-subtle);
  border: 1px dashed var(--accent);
  border-radius: var(--radius);
  padding: 1.5rem;
  margin: 1.5rem 0 1.5rem;
}

.ocr-zone h2,
.upload-zone h2 {
  font-size: var(--text-body);
  margin-bottom: 0.35rem;
}

.batch-drafts-panel {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 1rem 1.25rem;
  margin: 0 0 1.5rem;
}

.batch-drafts-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
  margin-bottom: 0.75rem;
}

.batch-drafts-list {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}

.batch-draft-chip {
  display: inline-flex;
  align-items: center;
  gap: 0.45rem;
  padding: 0.35rem 0.65rem;
  border-radius: 999px;
  border: 1px solid var(--border);
  background: var(--surface-subtle);
  font-size: var(--text-sm);
}

.batch-draft-chip--active {
  border-color: var(--accent);
  background: var(--surface);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 20%, transparent);
}

.batch-draft-chip--excluded {
  opacity: 0.55;
}

.batch-draft-tab-btn {
  background: transparent;
  border: none;
  padding: 0;
  color: inherit;
  font: inherit;
  font-weight: 500;
  cursor: pointer;
}

.file-picker {
  position: relative;
  display: flex;
  align-items: center;
  gap: 0.85rem;
  flex-wrap: wrap;
}

.file-picker-input {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

.file-picker-btn {
  margin: 0;
}

.file-picker-btn svg {
  width: 17px;
  height: 17px;
  flex-shrink: 0;
}

.file-picker-btn--secondary {
  background: var(--surface);
  color: var(--text);
  border-color: var(--border);
}

.file-picker-btn--secondary:hover {
  background: var(--surface);
  border-color: var(--accent);
  color: var(--accent);
}

.file-picker-input:focus-visible + .file-picker-btn {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.file-picker-input:disabled + .file-picker-btn {
  opacity: 0.45;
  cursor: not-allowed;
  pointer-events: none;
  transform: none;
}

.file-picker-hint {
  font-size: var(--text-sm);
  color: var(--muted);
}

.upload-preview {
  display: flex;
  align-items: center;
  gap: 1rem;
  flex-wrap: wrap;
  margin-top: 1rem;
}

.upload-preview-img {
  width: 120px;
  height: 80px;
  object-fit: cover;
  border-radius: 8px;
  border: 1px solid var(--border);
}

.recipe-detail-cover {
  width: 100%;
  max-height: 420px;
  object-fit: cover;
  border-radius: var(--radius);
  margin-top: 1.25rem;
  border: 1px solid var(--border);
}

.ocr-status {
  display: flex;
  align-items: flex-start;
  gap: 0.65rem;
  margin-top: 0.9rem;
  padding: 0.75rem 1rem;
  border-radius: 8px;
  font-size: var(--text-sm);
  font-weight: 500;
  border: 1px solid var(--border);
}

.ocr-status-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  font-size: 0.75rem;
  font-weight: 700;
  flex-shrink: 0;
  margin-top: 1px;
}

.ocr-status--success .ocr-status-icon {
  background: #ABEFC6;
  color: var(--success);
}

.ocr-status--error .ocr-status-icon {
  background: #FECDCA;
  color: var(--danger);
}

.ocr-status[hidden] {
  display: none;
}

.ocr-status--processing {
  background: var(--surface);
  border-color: var(--accent);
  color: var(--text);
}

.ocr-status--success {
  background: #ECFDF3;
  border-color: #ABEFC6;
  color: var(--success);
}

.ocr-status--error {
  background: #FEF3F2;
  border-color: #FECDCA;
  color: var(--danger);
}

.ocr-spinner {
  width: 16px;
  height: 16px;
  border: 2px solid var(--border);
  border-top-color: var(--accent);
  border-radius: 50%;
  animation: ocr-spin 0.75s linear infinite;
  flex-shrink: 0;
  margin-top: 2px;
}

@keyframes ocr-spin {
  to {
    transform: rotate(360deg);
  }
}

.form-section {
  padding-top: 1.5rem;
  margin-top: 1.5rem;
  border-top: 1px solid var(--border);
}

.field {
  display: flex;
  flex-direction: column;
  gap: 0.4rem;
  margin-bottom: 1rem;
}

.field label {
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--text);
}

.field input,
.field textarea,
.field select,
.inline-input {
  padding: 0.62rem 0.85rem;
  border: 1px solid var(--border);
  border-radius: 8px;
  font-family: var(--font-body);
  font-size: var(--text-body);
  background: var(--surface);
  color: var(--text);
  transition: border-color 160ms cubic-bezier(0.22, 1, 0.36, 1);
}

.field input:focus,
.field textarea:focus,
.field select:focus,
.inline-input:focus {
  outline: none;
  border-color: var(--accent);
}

.form-grid-4 {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 1rem;
}

.form-grid-2 {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 1rem;
}

.row-actions {
  display: flex;
  gap: 0.75rem;
  flex-wrap: wrap;
  align-items: center;
}

/* Checklist */
.checklist {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 0.5rem 1.5rem;
}

.check-item {
  display: flex;
  align-items: center;
  gap: 0.9rem;
  padding: 0.95rem 0;
  border-bottom: 1px solid var(--border);
  cursor: pointer;
}

.check-item:last-child {
  border-bottom: none;
}

.check-item input[type="checkbox"] {
  width: 18px;
  height: 18px;
  accent-color: var(--accent);
  cursor: pointer;
}

.check-item.done span {
  text-decoration: line-through;
  color: var(--muted);
}

/* Status text */
.muted {
  color: var(--muted);
}

.text-sm {
  font-size: var(--text-sm);
}

.error-text {
  color: var(--danger);
  font-size: var(--text-sm);
  font-weight: 600;
}

.auth-alert {
  margin: 0.75rem 0 0;
  padding: 0.75rem 1rem;
  border-radius: 8px;
  border: 1px solid #FECDCA;
  background: #FEF3F2;
  color: var(--danger);
  font-size: var(--text-sm);
  font-weight: 500;
}

.success-text {
  color: var(--success);
  font-size: var(--text-sm);
  font-weight: 600;
}

/* Footer */
.site-footer {
  border-top: 1px solid var(--border);
  padding: 2rem 0;
  color: var(--muted);
  font-size: var(--text-sm);
}

.footer-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  flex-wrap: wrap;
}

@media (max-width: 900px) {
  .recipe-lead,
  .craft-grid,
  .recipe-sheet {
    grid-template-columns: 1fr;
  }

  .ingredients-panel {
    position: static;
  }
}

@media (max-width: 680px) {
  .form-grid-4,
  .form-grid-2 {
    grid-template-columns: 1fr 1fr;
  }

  .hero-stage {
    min-height: 82dvh;
    padding: 7rem 0 3.5rem;
  }
}

@media (max-width: 480px) {
  .form-grid-4,
  .form-grid-2 {
    grid-template-columns: 1fr;
  }
}

@media (prefers-reduced-motion: reduce) {
  .hero-content {
    animation: none;
  }
  .btn,
  .recipe-lead,
  .recipe-item,
  .site-header,
  .nav-links a,
  .nav-auth,
  .segmented-option span {
    transition: none;
  }
  .ocr-spinner {
    animation: none;
  }
}
"#;

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="es">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <link rel="preconnect" href="https://fonts.googleapis.com"/>
                <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous"/>
                <link
                    rel="stylesheet"
                    href="https://fonts.googleapis.com/css2?family=Bricolage+Grotesque:opsz,wght@12..96,500;12..96,600;12..96,700;12..96,800&family=Plus+Jakarta+Sans:wght@400;500;600;700&display=swap"
                />
                <AutoReload options=options.clone()/>
                <HydrationScripts options=options/>
                <MetaTags/>
                <style>{APP_CSS}</style>
                <script>
                    "document.addEventListener('DOMContentLoaded',function(){var u=function(){var h=document.querySelector('header.site-header');if(h){h.classList.toggle('is-scrolled',window.scrollY>24);}};window.addEventListener('scroll',u,{passive:true});u();});"
                </script>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[component]
fn SiteHeader() -> AnyView {
    let location = use_location();
    let current_user = expect_context::<CurrentUserResource>().0;
    let header_class = move || {
        if location.pathname.get() == "/" {
            "site-header site-header--hero"
        } else {
            "site-header"
        }
    };

    view! {
        <header class=header_class>
            <div class="container header-inner">
                <A href="/" attr:class="brand">"Recetario"</A>
                <nav class="nav-links" aria-label="Navegación principal">
                    <A href="/recipes">"Recetas"</A>
                    <Suspense fallback=move || view! { <A href="/login" attr:class="nav-auth">"Iniciar sesión"</A> }>
                        {move || match current_user.get() {
                            Some(Ok(Some(user))) => view! {
                                <A href="/shopping-list">"Lista de la compra"</A>
                                <A href="/collections">"Colecciones"</A>
                                <A href="/recipes/new">"Nueva receta"</A>
                                <span class="nav-user">{format!("@{}", user.username)}</span>
                                <form method="post" action="/logout" style="display:inline; margin:0;">
                                    <button
                                        id="nav-logout-btn"
                                        type="submit"
                                        class="nav-auth"
                                    >
                                        "Cerrar sesión"
                                    </button>
                                </form>
                            }.into_any(),
                            _ => view! {
                                <A href="/login" attr:class="nav-auth">"Iniciar sesión"</A>
                            }.into_any(),
                        }}
                    </Suspense>
                </nav>
            </div>
        </header>
    }
    .into_any()
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    let current_user = Resource::new(|| (), |_| get_current_user());
    provide_context(CurrentUserResource(current_user));

    view! {
        <Title text="Recetario | Cocina del hogar"/>
        <Router>
            <SiteHeader/>

            <main class="main-content">
                <Routes fallback=|| view! {
                    <div class="page-shell">
                        <div class="container">
                            <h1>"Página no encontrada"</h1>
                            <p class="muted">"La ruta que buscas no existe en este recetario."</p>
                        </div>
                    </div>
                }>
                    <Route path=path!("/") view=HomePage/>
                    <Route path=path!("/recipes") view=RecipesPage/>
                    <Route path=path!("/recipes/new") view=RecipeFormPage/>
                    <Route path=path!("/recipes/:id") view=RecipeDetailPage/>
                    <Route path=path!("/shopping-list") view=ShoppingListPage/>
                    <Route path=path!("/collections") view=CollectionsPage/>
                    <Route path=path!("/collections/:id") view=CollectionDetailPage/>
                    <Route path=path!("/login") view=LoginPage/>
                    <Route path=path!("/register") view=RegisterPage/>
                </Routes>
            </main>

            <footer class="site-footer">
                <div class="container footer-inner">
                    <span class="brand" style="font-size:1.15rem;">"Recetario"</span>
                    <div class="nav-links">
                        <A href="/recipes">"Recetas"</A>
                        <Suspense fallback=|| ()>
                            {move || match current_user.get() {
                                Some(Ok(Some(_))) => view! {
                                    <A href="/shopping-list">"Lista de la compra"</A>
                                    <A href="/collections">"Colecciones"</A>
                                }.into_any(),
                                _ => ().into_any(),
                            }}
                        </Suspense>
                    </div>
                    <span>"Recetario · Cocina del hogar"</span>
                </div>
            </footer>
        </Router>
    }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_body(App);
}
