# Building PoE Local Stash

You only need this to change the app. To use it, get the ready-made one from the [front page](README.md).

It is a Tauri app: Rust in `src-tauri/`, React in `src/`.

```bash
npm install
npm run tauri dev      # the app
npm test               # the screens
npm run test:rust      # the Rust side
npm run typecheck
npm run lint
```

To try the reader on a saved screenshot of the whole game window, from `src-tauri/`:
`cargo run --example read_page -- screenshot.png`

The Windows `.exe`, built on Linux (needs clang, lld, llvm and cargo-xwin). The first makes the files in `dist-release/`; the
second also makes a draft release from them, which nobody sees until it is published on GitHub. Raise the version in
`src-tauri/Cargo.toml` and say what changed in `CHANGELOG.md` first. Both need the signing key.

```bash
scripts/release.sh --build-only
scripts/release.sh
```
