# 3DPrint Ledger

![3DPrint Ledger and a technical drawing of an FDM printer](docs/ledger-print-bed.svg)

**Latest release · [0.1.11](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.11)**

| Windows x64 | Debian / Ubuntu x64 | macOS universal |
| --- | --- | --- |
| Download the setup `.exe` under **Assets** | Download the `.deb` under **Assets** | Download the `.dmg` under **Assets** |

[Open release downloads](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.11) · [All releases](https://github.com/postmanpat-303/3DPrint_Ledger/releases) · [Build from source](#build-from-source)

3DPrint Ledger is a local desktop app for small 3D-printing workshops. Take repeat orders, check what’s ready for collection, and keep track of payments, expenses and filament.

## Theme gallery

Choose a theme under **Settings → Appearance**. Select any screenshot to view it full size. These examples use sample data. A fresh install starts with an empty ledger.

### Copper Lover · Product costs

The fluted planter sells for **€12.00** and costs an estimated **€4.02** to make, leaving **€7.98** per item. Expand a product’s breakdown to see where the money goes. Enter a labour cost per item to update the profit and margin immediately, or leave it blank for zero.

[![Copper Lover product cards showing costs and margins for three planter designs](docs/themes/copper.png)](docs/themes/copper.png)

| Light · Orders | Synthwave · Overview |
| --- | --- |
| [![Light theme with an expanded order for two fluted planters](docs/themes/light.png)](docs/themes/light.png) | [![Synthwave dashboard with monthly sales, receipts, expenses and the print queue](docs/themes/synthwave.png)](docs/themes/synthwave.png) |
| Check quantities, fulfil items and record payments. | See what’s printing and how much is still owed. |
| **Dark Soul · Filament** | **Dark · Settings** |
| [![Dark Soul showing empty, low and in-stock PETG colours](docs/themes/soul.png)](docs/themes/soul.png) | [![Dark theme showing the appearance picker and electricity rate](docs/themes/dark.png)](docs/themes/dark.png) |
| Spot low or empty rolls by material and colour. | Change the theme, set your electricity rate and choose a backup folder. |

## From sliced file to sale

- **Estimate print costs.** Import supported sliced 3MF or G-code files to check filament use by colour and print time. Combine the printer’s wattage with your electricity rate to estimate power costs per item.
- **Restock filament.** Track purchases by roll and compare costs per kilogram. Paste a Geeetech order to review its filament lines before importing.
- **Take repeat orders.** Choose products from a reseller’s catalogue at their agreed prices. Track each job through printing and collection.
- **Reconcile payments.** Record payment when you mark an order as sold or add it later. Compare sales with receipts and expenses in Reports.

## What’s new in 0.1.11

Product cards now show estimated cost per item, profit and margin. Expand the breakdown for filament by colour, electricity, printer wear, packaging and labour. Edit labour per item to see totals change immediately. Leave it blank for zero. New sales keep the cost estimate available at the time of sale. Earlier sales are unchanged.

[Buy me a coffee](https://buymeacoffee.com/postmanpat)

## Installation and storage

- **Windows x64** · Run the setup `.exe`. Ledger uses Microsoft Edge WebView2.
- **Debian / Ubuntu x64** · Open the downloaded `.deb` in your package manager, or run `sudo apt install ./<downloaded-file>.deb` from its folder after substituting its filename. The Linux package is built on Ubuntu 22.04.
- **macOS** · Open the `.dmg` and drag 3DPrint Ledger to Applications. The app is ad-hoc signed and has not been notarised by Apple, so macOS may block it.
- **Local data** · Ledger stores records in SQLite on your computer. Set a backup folder under **Settings** to save copies locally or to a mounted NAS.

## Build from source

Ledger uses Rust, Tauri 2, Svelte, TypeScript and SQLite. Install Node.js 22+, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform.

```sh
npm ci
npm run tauri dev
```

See the [workshop and development guide](docs/guide.md) for a test walkthrough, development checks and backup details.
