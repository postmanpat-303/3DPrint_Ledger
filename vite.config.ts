import { readFileSync } from 'node:fs';
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Keep the offline credits in sync with both dependency lockfiles.
const packages = JSON.parse(readFileSync('package-lock.json','utf8')).packages;
const npm = Object.keys(packages).filter(Boolean).map(path => {
  const pkg = packages[path];
  return [pkg.name ?? path.split('node_modules/').pop(), pkg.version, pkg.license].filter(Boolean).join(' · ');
});
const cargo = readFileSync('src-tauri/Cargo.lock','utf8').split('[[package]]').flatMap(entry => {
  const match = entry.match(/name = "([^"]+)"\s+version = "([^"]+)"/);
  return match && match[1] !== 'ledger' ? [match[1]+' · '+match[2]] : [];
});

export default defineConfig({
  plugins: [svelte()],
  define: { __LEDGER_CREDITS__: JSON.stringify({npm:[...new Set(npm)].sort(),cargo:cargo.sort()}) },
  server: { host: '127.0.0.1', port: 1420 }, clearScreen: false
});
