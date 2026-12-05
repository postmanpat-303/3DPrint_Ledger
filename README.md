# 3DPrint Ledger

**Orders, payments, expenses and filament stock for a small 3D-printing workshop.**

A local-first desktop app for makers who sell a small catalogue to repeat customers. Add your product photos and reseller prices, then use them to enter the next order in a few clicks.

[Download the desktop preview](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.0-preview.1) · [What it does](#what-it-does) · [Build from source](#build-from-source)

![3DPrint Ledger overview with monthly sales, receipts, expenses and a colour-coded production queue](https://github.com/postmanpat-303/3DPrint_Ledger/releases/download/v0.1.0-preview.1/workshop-overview.png)

## What it does

| In the workshop | In the app |
| --- | --- |
| A reseller calls for another batch | Open their catalogue with product photos and agreed prices. Use **Repeat last order** to start with the previous quantities. |
| An order is collected | Choose **Mark as sold**. Payment is preselected for the remaining amount. Untick it when payment is due later, or record partial payments as they arrive. |
| New spools arrive | Enter the final price you paid, the roll count and weight. See the cost per roll and per kilogram. Paste a Geeetech order to review and import its filament lines together. |
| A roll runs out | Log **1 kg used** against its material and colour. Stock is estimated in kilograms, and sales can be recorded independently. |
| You want to estimate print electricity | Save a rate in Settings and add the printer’s measured average watts. Import a supported sliced plate to use its print time. |
| You want a copy of the books | Export sales, receipts and expenses to CSV. Save a local database backup, or point backups at a folder on a mounted NAS. |

### Filament stock

See what’s on hand by material and colour, record usage as you go, and open a previous purchase to check its cost or buy the same rolls again.

![Filament stock by material and colour, with kilograms remaining and Use filament and Buy again actions](https://github.com/postmanpat-303/3DPrint_Ledger/releases/download/v0.1.0-preview.1/filament-stock.png)

*Screenshots show the app interface populated with sample workshop data. A fresh install opens an empty ledger.*

## Try the desktop preview

1. Open the [preview release](https://github.com/postmanpat-303/3DPrint_Ledger/releases/tag/v0.1.0-preview.1) and expand **Assets**.
2. On **Windows x64**, download and run the setup `.exe`. The app uses Microsoft Edge WebView2.
3. On **Ubuntu x64**, download the `.deb` and install it with your package manager, or run `sudo apt install ./<downloaded-file>.deb` from the download folder after substituting its filename. The Linux package is built on Ubuntu 22.04.
4. Open **Products** to add your first item, then assign it to a **Reseller** and place a test order.

The ledger lives in a local SQLite database. Set up a backup folder under **Settings** before committing a lot of workshop history. A Windows mapped drive and a Linux NAS mount can each be used as a backup destination.

## Build from source

The app uses Rust, Tauri 2, Svelte, TypeScript and SQLite. Install Node.js 22+, stable Rust and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform.

```sh
npm ci
npm run tauri dev
```

See the [workshop and development guide](docs/guide.md) for a test walkthrough, development checks and details on local storage and backups.
