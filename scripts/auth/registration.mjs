#!/usr/bin/env node
import {prepare, accept} from './continuity.mjs';
import {unlock} from './prompt.mjs';
import {require, AuthError} from './protocol.mjs';

async function main() {
  const [cmd, dir, file, confirm, ...extra] = process.argv.slice(2);
  require(!extra.length && ['prepare','accept'].includes(cmd) && dir && file &&
    confirm === '--confirm-offline-continuity', 'explicit_offline_confirmation_required');
  let original, destination, repeat;
  try {
    if (cmd === 'prepare') original = unlock('Original vault passphrase:');
    destination = unlock('Destination vault passphrase (at least 20 characters):');
    if (cmd === 'prepare') {
      repeat = unlock('Confirm destination vault passphrase:');
      require(destination.equals(repeat), 'vault_passphrase_mismatch');
      await prepare(dir, file, original, destination);
      console.log('Encrypted registration prepared. Import privately within 15 minutes.');
    } else {
      accept(dir, file, destination);
      console.log('Returning identity installed, signed out. Usage unresolved. Inference disabled.');
    }
  } finally {
    original?.fill(0);
    destination?.fill(0);
    repeat?.fill(0);
  }
}
main().catch(error => {
  console.error(error instanceof AuthError ? error.message :
    'Registration transfer unavailable. Preserve all records and review privately.');
  process.exitCode = 1;
});
