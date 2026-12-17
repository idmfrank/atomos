'use strict';

const $ = id => document.getElementById(id);
const dialog = document.querySelector('dialog');
const rail = $('rail');
const composer = $('message');
const main = document.querySelector('main');
const phone = matchMedia('(max-width:850px)');
const instance = 'Pip';
const portrait = 'pip.svg';
const icons = {
  search:'M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0m-2 5 6 6',
  plus:'M12 4v16M4 12h16', x:'M6 6l12 12M18 6 6 18',menu:'M3 6h18M3 12h18M3 18h18',
  layers:'m12 3 10 5-10 5L2 8zM2 12l10 5 10-5M2 16l10 5 10-5',
  leaf:'M4 18C-1 5 15 8 20 3c1 10-1 20-16 15zm-2 3 12-10',
  folder:'M3 6q0-2 2-2h5l2 3h7q2 0 2 2v9q0 2-2 2H5q-2 0-2-2z',
  radio:'M14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M7 7a7 7 0 0 0 0 10m10 0a7 7 0 0 0 0-10M4 4a11 11 0 0 0 0 16m16 0a11 11 0 0 0 0-16',
  flask:'M8 3h8m-6 0v6l-6 10q-1 2 2 2h12q3 0 2-2L14 9V3M7 14h10',
  history:'M3 11a9 9 0 1 1 2 7M3 5v6h6m3-4v5l3 2',
  git:'M6 3v13m2 3a2 2 0 1 1-4 0 2 2 0 1 1 4 0m12-14a2 2 0 1 1-4 0 2 2 0 1 1 4 0m-2 2C18 16 8 9 6 17',
  bolt:'m14 2-11 12h8l-1 8 11-13h-8z',up:'M12 20V4m-7 7 7-7 7 7',
  right:'m9 6 6 6-6 6', ok:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M8 12l3 3 5-6',
  spark:'M10 4Q10 13 2 13Q10 13 10 22Q10 13 18 13Q10 13 10 4ZM19 2v6m-3-3h6',
  fork:'M12 21v-7L5 7m0 6V7h6m1 7 7-7m-6 0h6v6',
  clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l4 2',
  pause:'M8 5v14m8-14v14', play:'M6 4v16l14-8z'
};
const icon = key => `<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor"
  stroke-linejoin="round" stroke-linecap="round" stroke-width="1.8"><path d="${icons[key]}"/></svg>`;
const esc = value => String(value).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');
const avatar = `<img class="avatar" src="${portrait}" alt="">`;
const label = by => ({owner:'You', local:instance, ai:'OpenAI'})[by];
const choices = {
  wait:['Wait for all 12 products','Delay the release until every product is searchable.','clock'],
  partial:['Release the 9 available products','Launch sooner. Three products will be missing until the next import.','play']
};
let state = Workspace.start();
const current = () => state.projects[state.active];
const paused = () => state.waiting !== null;
const say = text => { $('status').textContent = text; };
const action = (key, title, details, glyph) =>
  `<button type="button" class="option" data-act="${key}">${icon(glyph)}<span>${esc(title)}<small>${esc(details)}</small></span>${icon('right')}</button>`;

document.querySelectorAll('[data-icon]').forEach(b => b.insertAdjacentHTML('afterbegin',icon(b.dataset.icon)));
$('identity').innerHTML = avatar + `<div><b>${instance}</b><small>Simulated instance</small></div>`;

function card(view) {
  if (view === 'receipt') return `<button class="check" data-act="receipt">
    <span class="checkText">${icon('ok')}Import check</span>
    <span class="meter" aria-hidden="true">${'<i></i>'.repeat(12)}</span>
    <span class="count">9 of 12</span><span class="mini">View evidence ${icon('right')}</span></button>`;
  if (view !== 'decision') return '';
  if (current().choice) return '<button class="mini" data-act="saved">View recorded decision</button>';
  return `<section class="decision"><span class="tag wait">${icon('fork')}Decision needed</span>
    <h2>How should we handle the missing products?</h2>
    ${action('wait', ...choices.wait)}${action('partial', ...choices.partial)}</section>`;
}

function row(m,i) {
  const attrs = `id="entry${i}" tabindex="-1"`;
  if (m.by === 'owner') return `<article ${attrs} class="owner"><span class="sr">You</span>${esc(m.text)}</article>`;
  const ai = m.by === 'ai';
  return `<article ${attrs}>
    ${ai ? '<span class="avatar ai">'+icon('spark')+'</span>' : avatar}
    <div class="copy"><div class="who"><b>${label(m.by)}</b>
      <span class="role">${ai ? 'Simulated suggestion' : 'Local instance'}</span></div>
      <p>${esc(m.text)}</p>${card(m.view)}</div></article>`;
}

function resize() {
  composer.style.height = 'auto';
  composer.style.height = composer.scrollHeight+'px';
  $('send').disabled = !composer.value.trim();
}
function render(jump = null) {
  const p = current();
  $('name').textContent = p.name;
  $('repo').innerHTML = icon('git')+esc(p.repo);
  $('projects').innerHTML = state.projects.map((v,i) =>
    `<button data-act="project" data-i="${i}" ${i===state.active ? 'aria-current="page"' : ''}>
      <span class="projectIcon ${v.icon}">${icon(v.icon)}</span><span class="clip">${esc(v.name)}</span>
      ${v.unread ? '<i class="dot"><span class="sr">Unread activity</span></i>' : ''}</button>`).join('');
  $('mode').classList.toggle('wait',paused());
  $('mode').innerHTML = paused() ? icon('pause')+'AI paused' : icon('flask')+'Prototype';
  $('feed').innerHTML = '<div class="divider">Today</div>'+p.messages.map(row).join('');
  $('pauseBar').hidden = !paused();
  $('pauseBar').innerHTML = paused() ? `<b>AI paused · Reset unknown</b>
    <button data-act="check">Local check</button><button class="primary" data-act="demo">Manage pause</button>` : '';
  composer.value = p.draft;
  composer.placeholder = 'Message '+p.name+'…';
  resize();
  const history = $('history');
  if (jump !== null && $('entry'+jump)) {
    const target = $('entry'+jump);
    target.focus({preventScroll:true});
    target.scrollIntoView({block:'center'});
  } else history.scrollTop = history.scrollHeight;
  say(p.name+'. '+p.messages.at(-1).text);
}
function openPanel(title, html) {
  $('dialogTitle').textContent = title;
  $('content').innerHTML = html;
  if (!dialog.open) dialog.showModal();
  ($('content').querySelector('input') || dialog.querySelector('button')).focus();
}
function drawer(open) {
  rail.classList.toggle('show', open);
  $('shade').hidden = !open;
  main.inert = open;
  if (open) rail.querySelector('button').focus();
}
function chooseProject(index) {
  state.active = index;
  const p = current(), unread = p.unread;
  p.unread = 0;
  render(unread ? Math.max(0,p.messages.length-unread) : null);
  if (!unread) $('history').focus({preventScroll:true});
}
function list(activity) {
  const query = $('query').value.toLowerCase().trim();
  $('matches').innerHTML = current().messages.map((m,i) => {
    const haystack = [label(m.by),m.text,m.view, m.view==='decision' ? 'options missing products' : ''].join(' ');
    if (!haystack.toLowerCase().includes(query) || (activity && m.by==='owner')) return '';
    return `<button class="result" data-act="jump" data-i="${i}"><span>${label(m.by)}
      <small>${esc(m.text)}</small></span>${icon('right')}</button>`;
  }).reverse().join('') || '<p>No matching entries in this project.</p>';
}
function controls() {
  const task = paused() ? `<p>The brief for <b>${esc(state.projects[state.waiting].name)}</b> is paused. Capacity is unknown across all projects. A timer cannot confirm a reset.</p>
    ${action('resume','Simulate recovery','Confirm sample capacity and reuse the snapshot.','play')}
    ${action('cancel','Cancel brief','Keep the snapshot and end the simulation.','x')}` :
    `<p>All messages and checks are simulated in this tab. Use fictional inputs only. No data is sent or saved to disk by the app.</p>
    ${action('pause','Simulate a usage limit','Pause a project brief after its first local step.','pause')}`;
  openPanel(paused() ? 'AI usage paused' : 'Prototype controls',task+
    action('check','Run a local check','Works even while AI is paused.','ok')+
    action('reset','Reset prototype','Restore the original examples in this tab.','history'));
}

document.addEventListener('click', e => {
  const b = e.target.closest('[data-act]');
  if (!b) return;
  const key = b.dataset.act;
  if (key === 'menu') return drawer(true);
  if (rail.classList.contains('show')) drawer(false);
  const p = current();
  if (key === 'new') {
    openPanel('New project', `<form id="create">
      <p>Use fictional details. The repository link is simulated.</p>
      <label>Project name<input id="projectName" required maxlength="40" placeholder="Harbor"></label>
      <label>Git repository<input id="projectRepo" required maxlength="80" placeholder="studio/harbor"></label>
      <div role="alert" id="error"></div><div class="actions"><button type="button" data-act="dismiss">Cancel</button>
      <button class="primary">Create project</button></div></form>`);
    $('create').onsubmit = ev => {
      ev.preventDefault();
      const error = Workspace.create(state, $('projectName').value, $('projectRepo').value);
      if (error) { $('error').textContent = error; return; }
      dialog.close();
      render();
      composer.focus();
    };
    return;
  }
  if (key === 'demo') return controls();
  if (key === 'find' || key === 'activity') {
    openPanel(key==='find' ? 'Search history' : 'Project activity',
      '<input type="search" id="query" placeholder="Search this project" aria-label="Search this project"><div id="matches"></div>');
    $('query').oninput = () => list(key==='activity');
    return list(key==='activity');
  }
  if (key === 'receipt') return openPanel('Import evidence',`<p><b>Check completed · Target unmet</b></p>
    <p>The sample catalog requires 12 products. The local count found 9. Product IDs 04, 07 and 11 were absent.</p>
    <p>Source · Simulated import receipt 01<br>Requirement · All products must be searchable</p>
    <button class="primary" data-act="dismiss">Done</button>`);
  if (Object.hasOwn(choices,key)) return openPanel('Record this decision?',`
    <b>${choices[key][0]}</b><p>${choices[key][1]}</p>
    <p>This only records a choice in the demo. It cannot publish a catalog.</p>
    <div class="actions"><button data-act="dismiss">Go back</button>
    <button class="primary" data-act="confirm-${key}">Record decision</button></div>`);
  if (key === 'reset') return openPanel('Reset this tab?',`<p>Discard all sample changes and return to the first project?</p>
    <div class="actions"><button data-act="dismiss">Keep working</button><button class="primary" data-act="restart">Reset</button></div>`);
  if (key === 'quick') return openPanel('Quick actions',
    action('recap','Where did we leave off?','Read a local summary.','history')+
    action('check','Run a local check','Inspect the sample without using AI.','ok')+
    action('find','Search this conversation','Jump to an earlier message.','search')+
    action('demo','Prototype controls','Try a usage pause or reset the demo.','flask'));
  dialog.close();
  if (key === 'close') return $('menu').focus();
  if (key === 'dismiss') return;
  if (key === 'project') return chooseProject(Number(b.dataset.i));
  if (key === 'jump') return render(Number(b.dataset.i));
  if (key === 'saved') return render(p.messages.findIndex(m => m.view==='saved'));
  if (key === 'pause') Workspace.pause(state);
  if (key === 'check') Workspace.check(state);
  if (key === 'recap') Workspace.post(state,'Where did we leave off?');
  if (key === 'resume' || key === 'cancel') Workspace.finish(state,key==='resume');
  if (key === 'restart') state = Workspace.start();
  if (key.startsWith('confirm-')) Workspace.decide(state,key.slice(8));
  render();
  $('history').focus({preventScroll:true});
});
composer.oninput = () => { current().draft = composer.value; resize(); };
composer.onkeydown = e => {
  if (e.key==='Enter' && !e.shiftKey && !e.isComposing) {
    e.preventDefault();
    $('composer').requestSubmit();
  }
};
$('composer').onsubmit = e => {
  e.preventDefault();
  if (!composer.value.trim()) return;
  Workspace.post(state, composer.value);
  current().draft = '';
  render();
  composer.focus();
};
document.addEventListener('keydown', e => {
  if (dialog.open) return;
  if (e.key==='Escape' && main.inert) { drawer(false); $('menu').focus(); }
  if ((e.ctrlKey||e.metaKey) && e.key.toLowerCase()==='k') {
    e.preventDefault();
    document.querySelector('[data-act="find"]').click();
  }
});
phone.addEventListener('change', () => drawer(false));
render();
