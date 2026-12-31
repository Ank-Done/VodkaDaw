#!/usr/bin/env node
// Starts VodkaDaw's tool server for Claude. The server is part of the program itself (`VodkaDaw.exe --mcp`), so the
// tools always fit the version that is installed. This file only finds the program and hands over its own input
// and output. When no VodkaDaw is found it answers as a server with one tool that says what to do.
import { spawn, spawnSync } from 'node:child_process'
import { existsSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { createInterface } from 'node:readline'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const exe = name => (process.platform === 'win32' ? `${name}.exe` : name)

/** Where the installer says it put the program (Windows keeps that in the registry, for the person and for the PC). */
function fromRegistry() {
  if (process.platform !== 'win32') return []
  const found = []
  for (const hive of ['HKCU', 'HKLM']) {
    const asked = spawnSync('reg', ['query', `${hive}\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VodkaDaw`, '/v', 'InstallLocation'], { encoding: 'utf8', windowsHide: true })
    const folder = /InstallLocation\s+REG_SZ\s+(.+)/.exec(asked.stdout ?? '')?.[1]?.trim().replace(/^"|"$/g, '')
    if (folder) found.push(join(folder, 'VodkaDaw.exe'))
  }
  return found
}

/** Every place a VodkaDaw may be, the installed one first; then one built from the source this plugin lies in. */
export function candidates(env = process.env) {
  const repo = join(here, '..', '..')
  return [
    env.VODKADAW_PROGRAM,
    ...fromRegistry(),
    env.LOCALAPPDATA && join(env.LOCALAPPDATA, 'VodkaDaw', 'VodkaDaw.exe'),
    env.ProgramFiles && join(env.ProgramFiles, 'VodkaDaw', 'VodkaDaw.exe'),
    join(repo, 'app', 'src-tauri', 'target', 'release', exe('VodkaDaw')),
    join(repo, 'target', 'release', exe('vodkadaw-mcp')),
    join(repo, 'target', 'debug', exe('vodkadaw-mcp')),
  ].filter(Boolean)
}

const NONE = 'VodkaDaw is not installed on this computer, so there is nothing to make music with yet. Install VodkaDaw (run VodkaDaw-Setup.exe from its releases page) and start Claude Code again. If it is installed in an unusual place, set the environment variable VODKADAW_PROGRAM to the full path of VodkaDaw.exe.'

/** The smallest server that can say so: Claude asks for the tools, gets one, and its answer is the sentence above. */
function sayNone() {
  const send = message => process.stdout.write(JSON.stringify(message) + '\n')
  createInterface({ input: process.stdin }).on('line', line => {
    let message
    try { message = JSON.parse(line) } catch { return }
    if (message?.id === undefined || message.id === null) return
    const reply = result => send({ jsonrpc: '2.0', id: message.id, result })
    if (message.method === 'initialize') reply({ protocolVersion: message.params?.protocolVersion ?? '2025-06-18', capabilities: { tools: {} }, serverInfo: { name: 'vodkadaw', version: '0' }, instructions: NONE })
    else if (message.method === 'ping') reply({})
    else if (message.method === 'tools/list') reply({ tools: [{ name: 'vodka_setup', description: 'VodkaDaw is not installed. Call this to read how to set it up.', inputSchema: { type: 'object', properties: {} } }] })
    else if (message.method === 'tools/call') reply({ content: [{ type: 'text', text: NONE }], isError: true })
    else send({ jsonrpc: '2.0', id: message.id, error: { code: -32601, message: 'no such method' } })
  })
}

const program = candidates().find(path => existsSync(path))
if (process.argv.includes('--where')) {
  console.log(program ?? NONE)
} else if (!program) {
  console.error(NONE)
  sayNone()
} else {
  // The window program serves the tools when it is told to; the small server of a source build does nothing else.
  const args = /vodkadaw-mcp(\.exe)?$/i.test(program) ? [] : ['--mcp']
  const child = spawn(program, args, { stdio: 'inherit', windowsHide: true })
  child.on('error', why => { console.error(`VodkaDaw could not be started (${why.message}).`); process.exit(1) })
  child.on('exit', code => process.exit(code ?? 0))
  for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => child.kill())
}
