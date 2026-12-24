## What and why

<!-- What changes on the screen, the hub or the panel, and why. -->

## Checks

- [ ] Gates run: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; in `web/`: `npm run check`, `npm run build`; in `docs-site/`: `npm run build`, `npm test`
- [ ] Golden frames unchanged, or re-blessed on purpose (`VESPER_BLESS=1`) and the new frames looked at
- [ ] Docs updated where behaviour changed (`docs-site/`)
- [ ] No AI attribution in commits or this description
