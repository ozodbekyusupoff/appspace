# AppSpace

Finds Windows apps by name and installs them with one button. [Website](https://appspace-app.web.app) · [Download AppSpace.exe](https://github.com/ozodbekyusupoff/appspace/releases/latest/download/AppSpace.exe) · [O'zbekcha](README.uz.md)

Windows 10 (1809) or later. The interface is in English, Russian and Uzbek.

It searches winget, Microsoft Store, Chocolatey, Scoop and GitHub at once. None of their own clients is needed: AppSpace downloads the file directly, compares it with the hash the source published, installs it quietly, and can uninstall it later. When a source publishes no hash (some GitHub releases, Store packages served by Microsoft), there is nothing to compare; for GitHub files the app page says so.

`AppSpace.exe` is not code-signed, so Windows may show "Windows protected your PC" the first time. The SHA-256 of each file is in its release notes.

## Build

Written in Rust with [NSH](https://nsh.dev) 0.11.1.

```sh
cargo run
cargo test
cargo test --test live -- --ignored --nocapture   # against the real sources

# Windows .exe from macOS or Linux (needs mingw-w64)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Installing works only on Windows. Search and the interface also open on macOS and Linux.

- `src/catalog/`: sources and ranking
- `src/install/`: download, install plan, the Windows part
- `src/store.rs`: app state and queue
- `src/ui/`, `src/pages/`: interface
- `site/`: the website

MIT license.
