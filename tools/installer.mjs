// Builds the Windows installer from the last commit, in a clean copy of the project (out/installer-tree), and lays it
// down beside this project's README as VodkaDaw-Setup.exe, with VodkaDaw.exe, the program itself, which runs without
// installing. What somebody is editing at the same moment can never slip into it.
//   node tools/installer.mjs "<who>" [--without-packs]
// The recorded instruments (packs/, too big for the repository) are laid in from out/packs first. Without them the
// build stops. --without-packs leaves them out, also when they are there: for an installer without violins and saxophones.
import { spawnSync } from 'node:child_process'
import { copyFileSync, cpSync, existsSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync } from 'node:fs'
import { homedir } from 'node:os'
import { delimiter, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const [who] = process.argv.slice(2).filter(a => !a.startsWith('--'))
const withoutPacks = process.argv.includes('--without-packs')
if (!who) {
  console.error('Usage: node tools/installer.mjs "<who>"')
  process.exit(2)
}
const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const tree = join(root, 'out', 'installer-tree')
const target = join(root, 'app', 'src-tauri', 'target')
const env = { ...process.env, CARGO_TARGET_DIR: target, PATH: join(homedir(), '.cargo', 'bin') + delimiter + (process.env.PATH ?? '') }
// The compiler writes the paths of source files into the program (for messages about crashes). They would show the name
// of the person who built it, so they get neutral names. The separator is the one of cargo, for paths with spaces.
const neutral = [[join(homedir(), '.cargo'), 'cargo'], [homedir(), 'home'], [root, 'vodkadaw'], [tree, 'vodkadaw']]
env.CARGO_ENCODED_RUSTFLAGS = neutral.map(([from, to]) => `--remap-path-prefix=${from}=${to}`).join('\x1f')
const run = (command, args, cwd = root, shell = false) => {
  const done = spawnSync(command, args, { cwd, env, stdio: 'inherit', shell })
  if (done.status !== 0) {
    console.error(`${command} ${args.join(' ')} ended with ${done.status ?? done.error}`)
    process.exit(done.status ?? 1)
  }
}
const git = (...args) => spawnSync('git', args, { cwd: root, encoding: 'utf8' }).stdout.trim()

const commit = git('rev-parse', 'HEAD')
if (existsSync(tree)) run('git', ['checkout', '--quiet', '--detach', commit], tree)
else run('git', ['worktree', 'add', '--quiet', '--detach', tree, commit])
const left = spawnSync('git', ['status', '--short'], { cwd: tree, encoding: 'utf8' }).stdout.trim()
if (left) {
  console.error(`The clean copy is not clean:\n${left}`)
  process.exit(1)
}
const version = JSON.parse(readFileSync(join(tree, 'app', 'src-tauri', 'tauri.conf.json'), 'utf8')).version
console.log(`VodkaDaw ${version} from ${commit.slice(0, 7)}`)

// The recorded instruments: into packs/ of this project (the program beside the README finds them there), and from
// there into the clean copy, where the bundle takes them as it takes the demos.
const packs = join(root, 'packs')
const laid = withoutPacks ? { status: 1 } : spawnSync(process.execPath, [join(root, 'tools', 'packs.mjs'), ...(existsSync(join(root, 'out', 'packs')) ? [] : ['--check'])], { cwd: root, stdio: 'inherit' })
for (const e of readdirSync(join(tree, 'packs'))) if (e !== 'README.md') rmSync(join(tree, 'packs', e), { recursive: true, force: true })
if (laid.status === 0) {
  for (const e of readdirSync(packs)) if (e !== 'README.md') cpSync(join(packs, e), join(tree, 'packs', e), { recursive: true })
} else if (withoutPacks) {
  console.error('BUILDING WITHOUT THE RECORDED INSTRUMENTS, as --without-packs asks.')
} else {
  console.error('Not built: the installer would have no recorded instruments. Make them (out/packs), or pass --without-packs.')
  process.exit(1)
}

// The screens: with the libraries that are installed already. A junction needs no rights of an administrator.
const modules = join(tree, 'app', 'ui', 'node_modules')
if (!existsSync(modules)) symlinkSync(join(root, 'app', 'ui', 'node_modules'), modules, 'junction')
run('npm', ['run', 'build'], join(tree, 'app', 'ui'), true)
run(process.execPath, [join(root, 'tools', 'cargo.mjs'), who, '--in', 'out/installer-tree/app/src-tauri', 'build', '--release', '--locked'])
run('npx', ['--yes', '@tauri-apps/cli@2', 'bundle', '--bundles', 'nsis'], join(tree, 'app', 'src-tauri'), true)

const program = readFileSync(join(target, 'release', 'VodkaDaw.exe')).toString('latin1')
for (const [from] of neutral) {
  if (program.includes(from) || program.includes(from.replaceAll('\\', '/'))) {
    console.error(`The program still holds the path ${from}: not laid down.`)
    process.exit(1)
  }
}

const folder = join(target, 'release', 'bundle', 'nsis')
const file = readdirSync(folder).find(name => name.includes(`_${version}_`) && name.endsWith('-setup.exe'))
if (!file) {
  console.error(`No installer of version ${version} in ${folder}`)
  process.exit(1)
}
const made = join(root, 'VodkaDaw-Setup.exe')
copyFileSync(join(folder, file), made)
// It finds the demo songs in the folder `demos` beside it, and the recorded instruments in `packs`.
copyFileSync(join(target, 'release', 'VodkaDaw.exe'), join(root, 'VodkaDaw.exe'))
console.log(`VodkaDaw-Setup.exe and VodkaDaw.exe: ${statSync(made).size.toLocaleString('en')} bytes, version ${version}, commit ${commit.slice(0, 7)}`)
