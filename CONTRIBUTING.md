# Contributing

Thanks for helping.

```bash
pnpm install
pnpm tauri dev
pnpm check   # tsc --noEmit + cargo check
pnpm test    # cargo test
```

CI also runs `pnpm i18n:check`, `cargo clippy --all-targets -- -D warnings`,
and compiles the server on macOS and Windows. Run `pnpm i18n:check` after
touching `locales/`.

- Keep the server logic in `src-tauri/src/server/` free of Tauri types so it stays testable.
- Add a test only for logic where a silent regression is costly: path resolution,
  auth, uploads, Range handling. UI copy and wiring do not need tests.
- Run `cargo fmt` and `cargo clippy -- -D warnings` before opening a PR.
- The logo lives in `assets/mark.svg` only. After editing it run `pnpm icons`,
  which regenerates the tray icons, the app icon and the PWA icons from that one
  file — nothing else should contain the shape.
- Security reports go to [SECURITY.md](SECURITY.md), never a public issue.

### Disk

A Rust build of this app is large, and it grows quietly. Two things keep it in check:

- `[lib] crate-type` is `["rlib"]`. Desktop builds do not need the `staticlib` /
  `cdylib` outputs the Tauri template generates for iOS and Android, and the static
  library alone was ~170 MB per release build.
- `pnpm clean` (which is `cargo clean`) after a release build or a long day of test
  runs. Every `pnpm tauri build` leaves a few hundred MB behind in
  `src-tauri/target`; here that reached 19 GB in a week of releases and test runs.
