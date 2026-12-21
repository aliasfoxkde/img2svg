#!/usr/bin/env node
// Start the local app, run the engine parity check against it, then stop it:
//   node scripts/run-parity.mjs [--resolution 300] [--colors 6] [files...]
// PARITY_PORT selects the port (default 3123).
import { spawn } from 'node:child_process';
import net from 'node:net';

const port = Number(process.env.PARITY_PORT || 3123);
const base = `http://127.0.0.1:${port}`;

const server = spawn(process.execPath, ['server.mjs'], {
  env: { ...process.env, HOST: '127.0.0.1', PORT: String(port) },
  stdio: ['ignore', 'ignore', 'inherit'],
});
const stop = () => {
  if (!server.killed) server.kill('SIGTERM');
};
process.on('exit', stop);

const waitForPort = async () => {
  for (let attempt = 0; attempt < 100; attempt += 1) {
    const open = await new Promise((resolve) => {
      const socket = net.connect(port, '127.0.0.1', () => {
        socket.end();
        resolve(true);
      });
      socket.on('error', () => resolve(false));
    });
    if (open) return;
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error(`server did not start on port ${port}`);
};

await waitForPort();
const check = spawn(
  process.execPath,
  ['scripts/check-wasm-parity.mjs', '--base', base, ...process.argv.slice(2)],
  { stdio: 'inherit' },
);
const code = await new Promise((resolve) => check.on('exit', resolve));
stop();
process.exit(code ?? 1);
