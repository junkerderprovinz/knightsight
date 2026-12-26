// Builds knightsight-desk-helper for the target of the running `tauri build` and leaves it
// where src-tauri/build.rs embeds it in the panel's exe. The Windows config runs it:
//
//   npm run tauri build -- [--target aarch64-pc-windows-msvc]

import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const app = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const root = resolve(app, '..')

const target =
  process.env.TAURI_ENV_TARGET_TRIPLE ?? execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (\S+)$/m)[1]

execFileSync(
  'cargo',
  ['build', '--release', '--locked', '--target', target, '-p', 'knightsight-tisch', '--bin', 'knightsight-desk-helper'],
  { cwd: root, stdio: 'inherit' },
)

const built = process.env.CARGO_TARGET_DIR ? resolve(root, process.env.CARGO_TARGET_DIR) : join(root, 'target')
const binaries = join(app, 'src-tauri', 'binaries')
mkdirSync(binaries, { recursive: true })
copyFileSync(join(built, target, 'release', 'knightsight-desk-helper.exe'), join(binaries, 'knightsight-desk-helper.exe'))
