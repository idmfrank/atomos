#!/usr/bin/env node
// Separate offline review. Never load the registration, vault or network client.
import {preview} from './proposal.mjs';
import {retained} from './retained.mjs';

const [command, dir, ...extra] = process.argv.slice(2);
const blocked = {live_inference_enabled: false, authorized_requests: 0};
try {
  let result;
  if (command === 'preview' && dir === undefined) result = preview();
  else if (command === 'retained' && dir && !extra.length) result = retained(dir);
  else throw Error('usage');
  console.log(JSON.stringify({...blocked, ...result}, null, 2));
} catch {
  console.error(JSON.stringify({...blocked, error: 'review_unavailable'}));
  process.exitCode = 1;
}
