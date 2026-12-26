// Builds knightsight-desk-helper and puts it where the Windows bundle picks it
// up as a sidecar, which lands beside the app's exe once installed:
//
//   npm run bundle:windows

import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const app = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const root = resolve(app, '..')

execFileSync('cargo', ['build', '--release', '--locked', '-p', 'knightsight-tisch', '--bin', 'knightsight-desk-helper'], {
  cwd: root,
  stdio: 'inherit',
})

const host = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (\S+)$/m)[1]
const target = process.env.CARGO_TARGET_DIR ? resolve(root, process.env.CARGO_TARGET_DIR) : join(root, 'target')
const binaries = join(app, 'src-tauri', 'binaries')
mkdirSync(binaries, { recursive: true })
copyFileSync(join(target, 'release', 'knightsight-desk-helper.exe'), join(binaries, `knightsight-desk-helper-${host}.exe`))
