// Read the supported reservation chain without disclosing identifiers or raw records.
import fs from 'node:fs';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {strictJson} from './strict-json.mjs';

const sha = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const markers = ['m2-4-probe.json', 'm2-4-followup.json', 'm2-4-compat.json'];

function check(condition) {
  if (!condition) throw Error('inconsistent');
}

// Only recognize the existing linked, unresolved reservation format. A different
// state requires independent review, even if a file claims settlement.
function readMarker(file) {
  const {O_RDONLY, O_NOFOLLOW, O_NONBLOCK} = fs.constants;
  const fd = fs.openSync(file, O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
  try {
    const m = fs.fstatSync(fd);
    check(m.isFile() && m.uid === process.getuid() && m.nlink === 1 &&
      (m.mode & 0o7777) === 0o600 && m.size > 0 && m.size <= 65536);
    const data = Buffer.alloc(m.size + 1);
    let n = 0;
    while (n < data.length) {
      const count = fs.readSync(fd, data, n, data.length - n, null);
      if (!count) break;
      n += count;
    }
    check(n === m.size && m.ctimeMs === fs.fstatSync(fd).ctimeMs);
    const text = new TextDecoder('utf-8', {fatal: true}).decode(data.subarray(0, n));
    const record = strictJson(text);
    check(JSON.stringify(record) + '\n' === text);
    return record;
  } finally {
    fs.closeSync(fd);
  }
}

export function retained(dir, lockedProfile = null) {
  check(process.platform === 'linux' && path.isAbsolute(dir) && fs.realpathSync(dir) === dir);
  const {O_RDONLY, O_DIRECTORY, O_NOFOLLOW} = fs.constants;
  const fd = fs.openSync(dir, O_RDONLY | O_DIRECTORY | O_NOFOLLOW);
  try {
    const m = fs.fstatSync(fd, {bigint: true});
    check(m.uid === BigInt(process.getuid()) && (m.mode & 0o7777n) === 0o700n);
    const root = '/proc/self/fd/' + fd;
    const checkLock = () => {
      const lock = fs.lstatSync(path.join(root, 'writer.lock'), {throwIfNoEntry: false});
      check(lockedProfile ? lock?.isDirectory() : !lock);
      check(!fs.lstatSync(path.join(root, 'registration-pending.json'), {throwIfNoEntry: false}));
    };
    checkLock();
    if (lockedProfile) {
      // A newer ledger format or additional charges require separate review.
      const expected = new Set(['writer.lock', 'host.json', 'profile.json', ...markers]);
      const dir = fs.opendirSync(root);
      try {
        for (let entry; (entry = dir.readSync()); ) check(expected.delete(entry.name));
        check(expected.size === 0);
      } finally { dir.closeSync(); }
    }
    const records = markers.map(name => readMarker(path.join(root, name)));
    checkLock();
    check(fs.fstatSync(fd, {bigint: true}).ctimeNs === m.ctimeNs);
    const first = records[0];
    const digest = s => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s);
    check(digest(first.binding) && digest(first.request_sha256) && typeof first.model === 'string' &&
      first.model.length > 0 && !Object.hasOwn(first, 'attempt'));
    let retained = 0;
    for (const [i, r] of records.entries()) {
      check(r.version === 1 && r.binding === first.binding && r.request_sha256 === first.request_sha256 &&
        r.model === first.model && Number.isSafeInteger(r.created_ms) && r.created_ms > 0 &&
        r.created_ms <= Date.now() && r.state === 'unknown' && r.outcome === 'unvalidated' &&
        r.reported_tokens === null && r.unknown_usage === true &&
        r.reserved_planning_tokens === 1024 && r.charged_planning_units === 1024);
      if (i > 0) {
        check(r.attempt === i + 1 && r.created_ms >= records[i - 1].created_ms &&
          r.previous_record_sha256 === sha(records[i - 1]) && r.prior_usage_unknown === true &&
          r.prior_retained_planning_units === retained &&
          r.cumulative_planning_units === retained + r.charged_planning_units);
      }
      retained += r.charged_planning_units;
    }
    check(records[2].original_record_sha256 === sha(first));
    const summary = {records: records.length, retained_planning_units: retained,
      provider_usage: 'unknown'};
    if (lockedProfile) {
      const {host, client_id, subject} = lockedProfile;
      check(first.binding === sha([host, client_id, subject]));
      return {...summary, chain_sha256: sha(records[2])};
    }
    return {...summary, account_verified: false};
  } finally {
    fs.closeSync(fd);
  }
}
