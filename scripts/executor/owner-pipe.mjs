// One private pipe, one fixed turn. No account credentials in arguments or logs.
import fs from 'node:fs';
import { ownerTurn, ownerProjectTurn } from './qualification.mjs';
import { codexPreview, taskReceipt } from '../auth/chat-grant.mjs';

function read(n) {
  const data = Buffer.alloc(n);
  for (let i = 0; i < n;) {
    const got = fs.readSync(0, data, i, n - i, null);
    if (!got) throw Error('short read');
    i += got;
  }
  return data;
}

function emit(record) {
  const bytes = Buffer.from(JSON.stringify(record) + '\n');
  if (bytes.length > 32768 || fs.writeSync(1, bytes) !== bytes.length) throw Error('pipe closed');
}

async function run() {
  if (process.getuid() === 0 || !fs.fstatSync(0).isFIFO() || !fs.fstatSync(1).isFIFO() ||
      process.argv.length !== 5) throw Error('private pipe required');
  const [, , mode, dir, anchor] = process.argv;
  const task = mode === 'project' || mode === 'project-test';
  const mock = mode === 'rehearse' || mode === 'project-test';
  if (mock ? anchor !== 'a'.repeat(32) : !['review', 'project'].includes(mode) || dir !== '/opt/account')
    throw Error('invalid mode');
  const size = read(6);
  const n = size.readUInt16BE(), length = size.readUInt32BE(2);
  if (n < 20 || n > 1024 || !length || length > 262144) throw Error('bad frame');
  const pass = read(n);
  try {
    const frame = JSON.parse(read(length).toString('utf8'));
    const request = task ? frame.request : frame;
    const account = { dir, pass, anchor };
    // The supervisor owns the maintenance window. Losing its pipe cancels
    // the decision. Recheck the saved history independently after settlement.
    const owner = { readerUpdated: true, allowAuth: true, includedOnly: true,
      idle() {
        emit({ idle: true });
        return read(1)[0] === 1;
      },
      confirm(review) {
        emit({ review });
        return read(64).toString('ascii');
      } };
    if (task) {
      const scope = frame.scope;
      const execute = async () => {
        const result = await ownerProjectTurn(request, account, owner, scope);
        const saved = await taskReceipt(account, scope);
        if (JSON.stringify(saved) !== JSON.stringify(result.receipt)) throw Error('status changed');
        return result;
      };
      if (mock) {
        const { simulateTask } = await import('./qualification-auth.test.mjs');
        emit({ project: await simulateTask(account, scope, execute) });
      } else emit({ project: await execute() });
      return;
    }
    const attempt = async () => {
      const { receipt } = await ownerTurn(request, account, owner);
      const saved = await codexPreview(dir, pass, anchor);
      if (JSON.stringify(receipt) !== JSON.stringify(saved)) throw Error('status changed');
      return receipt;
    };
    if (mock) {
      const { simulate } = await import('./qualification-auth.test.mjs');
      emit({ receipt: await simulate(account, attempt) });
    } else {
      emit({ receipt: await attempt() });
    }
  } finally {
    pass.fill(0);
  }
}

console.log = () => {};
try {
  await run();
} catch {
  process.exitCode = 1;
}
