# 3DPrint Ledger

![3DPrint Ledger and a technical drawing of an FDM printer](docs/ledger-print-bed.svg)

**Latest available build · [0.1.6 Preview](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.6-preview.1)**

| Windows x64 | Debian / Ubuntu x64 |
| --- | --- |
| Download the setup `.exe` under **Assets** | Download the `.deb` under **Assets** |

[Open release downloads](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.6-preview.1) · [All releases](https://github.com/postmanpat-303/3DPrint_Ledger/releases) · [Build from source](#build-from-source)

3DPrint Ledger is a local desktop app for small 3D-printing workshops. Take repeat orders, check what’s ready for collection, and keep track of payments, expenses and filament.

## Order to collection

Open **Orders** to enter a job from a reseller’s catalogue using their agreed prices. Keep track of what’s printing, ready or fulfilled. When a job is collected, record the sale and payment together, or record the payment later.

![Workshop overview showing monthly sales, receipts and the production queue](https://github.com/postmanpat-303/3DPrint_Ledger/releases/download/v0.1.6-preview.1/workshop-overview.png)

## Filament and print costs

Track spool purchases and usage by material and colour. Check the cost per roll and per kilogram, or paste a Geeetech order to review and import its filament lines. Use a printer’s measured wattage, your electricity rate and a supported sliced plate to estimate the electricity cost per item.

![Filament stock grouped by material and colour, with purchased and remaining quantities](https://github.com/postmanpat-303/3DPrint_Ledger/releases/download/v0.1.6-preview.1/filament-stock.png)

*Screenshots use sample workshop data. A fresh install starts with an empty ledger.*

## In this preview

See the installed version in the sidebar and check for updates in **Settings**. Filament stock is red when empty, amber below four rolls’ worth, and green from four rolls.

Edit a filament purchase to correct its colour or add, replace or remove its image. The stock heading follows the corrected colour.

Sport Telefon orders can split a single line across several football teams. Home-colour swatches sit next to each club, and the total quantity and price follow the team counts. You can also edit an unused order or delete a duplicate before recording a sale, payment or fulfilment.

## Installation and storage

- **Windows x64** · Run the setup `.exe`. Ledger uses Microsoft Edge WebView2.
- **Debian / Ubuntu x64** · Open the downloaded `.deb` in your package manager, or run `sudo apt install ./<downloaded-file>.deb` from its folder after substituting its filename. The Linux package is built on Ubuntu 22.04.
- **Local data** · Ledger stores records in SQLite on your computer. Set a backup folder under **Settings** to save copies locally or to a mounted NAS.

## Build from source

Ledger uses Rust, Tauri 2, Svelte, TypeScript and SQLite. Install Node.js 22+, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform.

```sh
npm ci
npm run tauri dev
```

See the [workshop and development guide](docs/guide.md) for a test walkthrough, development checks and backup details.
