// Starts an unpacked vanilla server and talks to it over RCON. Used by live.mjs.
import { spawn, execFileSync } from 'node:child_process';
import { createConnection } from 'node:net';
import { mkdirSync, writeFileSync, existsSync, rmSync } from 'node:fs';
import { join, delimiter } from 'node:path';

const PASSWORD = 'live-trace';

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** The class path of the unpacked server (`<vanilla>/lib`, see ../README.md). */
export const classpath = (vanilla, ...extra) => [...extra, join(vanilla, 'lib', '*')].join(delimiter);

export function compileAgent(source, outDir) {
  mkdirSync(outDir, { recursive: true });
  execFileSync('javac', ['-d', outDir, source], { stdio: 'inherit' });
  const manifest = join(outDir, 'manifest.txt');
  writeFileSync(manifest, 'Premain-Class: MethodTrace\n');
  const jar = join(outDir, 'method-trace.jar');
  // Class names with $ stay literal: no shell is involved.
  execFileSync('jar', ['cfm', jar, manifest, '-C', outDir, 'MethodTrace.class', '-C', outDir, 'MethodTrace$Transformer.class', '-C', outDir, 'MethodTrace$Transformer$Start.class']);
  return jar;
}

export class Rcon {
  static async connect(port) {
    const rcon = new Rcon();
    rcon.socket = createConnection(port, '127.0.0.1');
    rcon.buffer = Buffer.alloc(0);
    rcon.waiting = [];
    rcon.socket.on('data', (d) => rcon.onData(d));
    const fail = (e) => rcon.waiting.splice(0).forEach((w) => w.reject(e));
    rcon.socket.on('error', fail);
    rcon.socket.on('close', () => fail(new Error('RCON closed')));
    await new Promise((resolve, reject) => rcon.socket.once('connect', resolve).once('error', reject));
    await rcon.send(PASSWORD, 3);
    return rcon;
  }

  onData(data) {
    this.buffer = Buffer.concat([this.buffer, data]);
    while (this.buffer.length >= 4 && this.buffer.length >= 4 + this.buffer.readInt32LE(0)) {
      const length = this.buffer.readInt32LE(0);
      const body = this.buffer.subarray(12, 4 + length - 2).toString('utf8');
      this.buffer = this.buffer.subarray(4 + length);
      this.answer = (this.answer ?? '') + body;
      // Vanilla splits answers into packets of 4096 characters.
      if (body.length === 4096) continue;
      this.waiting.shift()?.resolve(this.answer);
      this.answer = '';
    }
  }

  send(text, kind = 2) {
    const body = Buffer.from(text, 'utf8');
    const packet = Buffer.alloc(14 + body.length);
    packet.writeInt32LE(10 + body.length, 0);
    packet.writeInt32LE(1, 4);
    packet.writeInt32LE(kind, 8);
    body.copy(packet, 12);
    return new Promise((resolve, reject) => {
      this.waiting.push({ resolve, reject });
      this.socket.write(packet);
    });
  }
}

/** Starts the server in `dir` (a fresh world every time) and waits until it is up. */
export async function startServer({ vanilla, dir, jvmArgs = [], port = 25599, rconPort = 25598, properties = {} }) {
  mkdirSync(dir, { recursive: true });
  rmSync(join(dir, 'world'), { recursive: true, force: true });
  writeFileSync(join(dir, 'eula.txt'), 'eula=true\n');
  const all = {
    'server-ip': '127.0.0.1',
    'server-port': port,
    'online-mode': false,
    'white-list': false,
    'enable-rcon': true,
    'rcon.port': rconPort,
    'rcon.password': PASSWORD,
    'pause-when-empty-seconds': -1,
    'enable-command-block': true,
    // The bot speaks the protocol without compression.
    'network-compression-threshold': -1,
    'spawn-protection': 0,
    'allow-flight': true,
    'max-tick-time': -1,
    'view-distance': 6,
    'simulation-distance': 6,
    'level-seed': 'live-trace',
    ...properties,
  };
  writeFileSync(join(dir, 'server.properties'), Object.entries(all).map(([k, v]) => `${k}=${v}\n`).join(''));
  const child = spawn('java', ['-Xmx3G', ...jvmArgs, '-cp', classpath(vanilla), 'net.minecraft.server.Main', 'nogui'], {
    cwd: dir,
    stdio: ['pipe', 'pipe', 'inherit'],
  });
  let log = '';
  let exited = false;
  child.stdout.on('data', (d) => (log += d));
  const exit = new Promise((resolve) => child.on('exit', (code) => { exited = true; resolve(code); }));
  while (!log.includes('RCON running')) {
    if (exited) throw new Error('the vanilla server stopped while starting:\n' + log.slice(-3000));
    await sleep(200);
  }
  const rcon = await Rcon.connect(rconPort);
  return {
    rcon,
    port,
    log: () => log,
    stop: async () => {
      child.stdin.write('stop\n');
      return exit;
    },
    alive: () => !exited,
  };
}

export const need = (path, hint) => {
  if (!existsSync(path)) throw new Error(`${path} is missing: ${hint}`);
};
