// Status only. The confined process receives a passphrase over a private pipe.
import { codexPreview } from '../auth/chat-grant.mjs';
import fs from 'node:fs';
import { accountPreview } from './broker.mjs';

const pass = Buffer.alloc(1025);
try {
  const preview = process.argv.length === 5 && process.argv[4] === '--codex-preview';
  if ((!preview && process.argv.length !== 4) || process.getuid() === 0 || !fs.fstatSync(0).isFIFO())
    throw Error('private pipe required');
  let size = 0;
  while (size < pass.length) {
    const count = fs.readSync(0, pass, size, pass.length - size);
    if (!count) break;
    size += count;
  }
  if (size < 20 || size > 1024) throw Error('invalid size');
  const read = preview ? codexPreview : accountPreview;
  const status = await read(process.argv[2], pass.subarray(0, size), process.argv[3]);
  console.log(JSON.stringify(status));
} catch {
  process.exitCode = 1;
} finally {
  pass.fill(0);
}
