# 3DPrint Ledger

![3DPrint Ledger and a technical drawing of an FDM printer](docs/ledger-print-bed.svg)

**Latest release · [0.1.10](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.10)**

| Windows x64 | Debian / Ubuntu x64 | macOS universal |
| --- | --- | --- |
| Download the setup `.exe` under **Assets** | Download the `.deb` under **Assets** | Download the `.dmg` under **Assets** |

[Open release downloads](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.10) · [All releases](https://github.com/postmanpat-303/3DPrint_Ledger/releases) · [Build from source](#build-from-source)

3DPrint Ledger is a local desktop app for small 3D-printing workshops. Take repeat orders, check what’s ready for collection, and keep track of payments, expenses and filament.

## Order to collection

Open **Orders** to enter a job from a reseller’s catalogue using their agreed prices. Keep track of what’s printing, ready or fulfilled. When a job is collected, record the sale and payment together, or record the payment later.

![Workshop overview showing monthly sales, receipts and the production queue](https://github.com/postmanpat-303/3DPrint_Ledger/releases/download/v0.1.10/workshop-overview.png)

## Filament and print costs

Track spool purchases and usage by material and colour. Check the cost per roll and per kilogram, or paste a Geeetech order to review and import its filament lines. Use a printer’s measured wattage, your electricity rate and a supported sliced plate to estimate the electricity cost per item.

![Filament stock grouped by material and colour, with purchased and remaining quantities](https://github.com/postmanpat-303/3DPrint_Ledger/releases/download/v0.1.10/filament-stock.png)

*Screenshots use sample workshop data. A fresh install starts with an empty ledger.*

## What’s new in 0.1.10

The first Mac download supports Apple silicon and Intel. The DMG is ad-hoc signed and has not been notarised by Apple, so macOS may block it. On Mac, import a sliced 3MF or G-code file for automatic weights. About now includes an optional Buy Me a Coffee link on all platforms.

[Buy me a coffee](https://buymeacoffee.com/postmanpat)

## Installation and storage

- **Windows x64** · Run the setup `.exe`. Ledger uses Microsoft Edge WebView2.
- **Debian / Ubuntu x64** · Open the downloaded `.deb` in your package manager, or run `sudo apt install ./<downloaded-file>.deb` from its folder after substituting its filename. The Linux package is built on Ubuntu 22.04.
- **macOS** · Open the `.dmg` and drag 3DPrint Ledger to Applications.
- **Local data** · Ledger stores records in SQLite on your computer. Set a backup folder under **Settings** to save copies locally or to a mounted NAS.

## Build from source

Ledger uses Rust, Tauri 2, Svelte, TypeScript and SQLite. Install Node.js 22+, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform.

```sh
npm ci
npm run tauri dev
```

See the [workshop and development guide](docs/guide.md) for a test walkthrough, development checks and backup details.
