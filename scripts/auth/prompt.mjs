import {spawnSync} from 'node:child_process';
import {require} from './protocol.mjs';

// Use the installed OS terminal password prompt; no secret argv/env,
// shell, agent fallback or cache. No noninteractive unlock.
export function unlock(label){
  require(process.stdin.isTTY&&process.stderr.isTTY,'interactive_tty_required');
  const r=spawnSync('/usr/bin/systemd-ask-password',['--timeout=60','--echo=no',label],{stdio:['inherit','pipe','inherit'],timeout:65000,maxBuffer:2048});
  const out=r.stdout;
  require(r.status===0&&Buffer.isBuffer(out),'vault_prompt_failed');
  const end=out.length&&out[out.length-1]===10?out.length-1:out.length;
  const pass=Buffer.from(out.subarray(0,end));out.fill(0);
  require(pass.length>=20&&pass.length<=1024&&!pass.includes(0)&&!pass.includes(10)&&!pass.includes(13),'vault_passphrase_length');
  return pass;
}
