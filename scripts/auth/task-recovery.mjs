// Imported only by a trusted, network-denied maintenance launcher. The launcher
// owns the unlock, the closed selection and the exclusive maintenance window.
import {createInterface} from 'node:readline/promises';
import {require} from './protocol.mjs';
import {taskRecovery} from './chat-grant.mjs';

export async function reviewTaskRecovery(account,selection,idle) {
  const input=process.stdin, output=process.stderr;
  require(input.isTTY && output.isTTY && typeof idle==='function','interactive_owner_required');
  return taskRecovery(account,selection,{idle,confirm:async review=>{
    const phrase='ACKNOWLEDGE '+review.decision.slice(0,16);
    const terminal=createInterface({input,output,historySize:0});
    const cancel=new AbortController();
    const stop=()=>cancel.abort();
    terminal.once('SIGINT',stop);
    terminal.once('close',stop);
    const timer=setTimeout(stop,Math.max(1,review.expires*1000-Date.now()));
    try {
      const line=await terminal.question([
        'Local acknowledgment only. Provider usage remains unknown.',
        'Project '+review.project+' task '+review.task,
        'Keep all '+review.retained_units+' units reserved for this closed attempt.',
        review.prior_calls+' prior calls. Total retained including this hold '+review.prior_retained_units+'.',
        'Only a different task in this project can enter a new review.',
        'No renewal, send, replay or credit spending. Zero requests authorized.',
        'Within two minutes type '+phrase+' to acknowledge. Enter cancels. '
      ].join('\n'),{signal:cancel.signal});
      return line===phrase ? review.decision : null;
    } catch (error) {
      if (error.name!=='AbortError') throw error;
      return null;
    } finally {
      clearTimeout(timer);
      terminal.close();
    }
  }});
}
