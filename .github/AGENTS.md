# Agents & Skills — Recetario

Repository-level instructions, workflow skills, and issue templates under `.github/`. For codebase architecture and Rust/Android conventions, see [`CLAUDE.md`](../CLAUDE.md) and [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md).

## Layout

```text
.github/
├── AGENTS.md                       # this index
├── copilot-instructions.md         # global engineering principles & workspace rules
├── references/
│   ├── issue-epic-template.md      # GitHub epic issue template
│   └── issue-sub-issue-template.md # GitHub sub-issue template
├── skills/
│   ├── git-commit/                 # Conventional Commits workflow
│   └── plan-to-issues/             # split a plan into an epic + sub-issues
└── workflows/
    ├── rust.yml                    # CI: workspace check, clippy, wasm32 check
    └── release.yml                 # tag-triggered Docker build & push to GHCR
```

## Skills

| Skill | Description |
|---|---|
| `git-commit` | Create well-formed Conventional Commits. |
| `plan-to-issues` | Split an approved plan into a tracking epic + sub-issues with task-list links, a Mermaid dependency graph, and native blocked-by relationships via the GitHub API. |

## Verification

Every Rust change should pass:

```bash
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p recetario-web --target wasm32-unknown-unknown --features hydrate
```
