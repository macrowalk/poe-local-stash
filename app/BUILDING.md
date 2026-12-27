# Building PoE Local Stash

You only need this to change the app. To use it, get the ready-made one from the [front page](../README.md).

It is a Tauri app: Rust in `src-tauri/`, React in `src/`. Everything here is run from this folder, `app/`.

```bash
cd app
npm install
npm run tauri dev      # the app
npm test               # the screens
npm run test:rust      # the Rust side
npm run typecheck
npm run lint
```

To try the reader on a saved screenshot of the whole game window, from `src-tauri/`:
`cargo run --example read_page -- screenshot.png`

The Windows `.exe`, built on Linux (needs clang, lld, llvm and cargo-xwin). The first makes the app in
`dist-release/`; the second also signs it and makes a draft release, which nobody sees until it is published on GitHub. Raise the version in
`src-tauri/Cargo.toml` and say what changed in `CHANGELOG.md` first. The second needs the signing key and asks for its password.

```bash
scripts/release.sh --build-only
scripts/release.sh
```

`scripts/release.sh --dev` publishes an early version, for players who turned on *Early versions* in *Settings*. It takes the place of
the one before on the `dev` release page. Its version ends in `-dev.1`, `-dev.2` and so on, and it has a signing key of its own.
