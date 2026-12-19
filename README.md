# Plain Dict

A local MDict reader built with Tauri, Rust, and TypeScript.

## Use

1. Import an `.mdx` dictionary.
2. Attach matching `.mdd` resource files when entries need CSS, images, or audio.
3. Search a headword and read the rendered definition.

Dictionary files stay in their original folders. The app stores only paths, enabled state, and lookup history.

## Develop

```bash
npm install
npm run tauri dev
```

## Test

```bash
cd src-tauri
cargo test
```
