// Owner-run offline registration handoff. This module has no network client.
import fs from 'node:fs';
import path from 'node:path';
import {require} from './protocol.mjs';
import {openRead, installReturning, withStore} from './store.mjs';
import {retained} from './retained.mjs';
import {seal, unseal} from './vault.mjs';

const domain = 'registration-continuity-v1';
const lifetime = 15 * 60 * 1000;

function privateParent(file) {
  const parent = path.dirname(file);
  require(process.platform === 'linux' && path.isAbsolute(file) &&
    path.resolve(file) === file && fs.realpathSync(parent) === parent, 'canonical_path_required');
  const m = fs.lstatSync(parent);
  require(m.isDirectory() && m.uid === process.getuid() && (m.mode & 0o7777) === 0o700,
    'private_parent_required');
}

export async function prepare(dir, file, originalPass, newPass) {
  privateParent(file);
  require(!originalPass.equals(newPass), 'distinct_passphrase_required');
  require(!file.startsWith(dir + '/'), 'separate_transfer_location_required');
  await withStore(dir, originalPass, store => {
    const p = store.profile;
    require(!store.pendingRegistration && !p.continuity &&
      ['active', 'signed_out'].includes(p.status), 'registration_not_ready');
    const usage = retained(dir, p);
    // Copy only the returning identity and a commitment to the linked history.
    const packet = seal({client_id:p.client_id, subject:p.subject, usage,
      created_ms:Date.now()}, newPass, domain);
    const fd = fs.openSync(file, 'wx', 0o600);
    try {
      fs.writeFileSync(fd, JSON.stringify(packet) + '\n');
      fs.fsyncSync(fd);
    } finally {
      fs.closeSync(fd);
    }
    const parent = fs.openSync(path.dirname(file), 'r');
    try { fs.fsyncSync(parent); } finally { fs.closeSync(parent); }
  }, {existing:true});
}

export function accept(dir, file, newPass) {
  privateParent(file);
  privateParent(dir);
  const packet = unseal(openRead(file), newPass, domain);
  const age = Date.now() - packet.created_ms;
  require(Number.isSafeInteger(packet.created_ms) && age >= 0 && age < lifetime &&
    Object.keys(packet).length === 4, 'invalid_or_expired_transfer');
  installReturning(dir, newPass, packet.client_id, packet.subject, packet.usage);
}
