'use strict';

// A single tab owns the entire simulation. No adapter, repository or task API.
const Workspace = (() => {
  const entry = (by, text, view = '') => ({ by, text, view });
  const sample = (name, repo, icon, messages) => ({
    name, repo, icon, messages, unread: 0, choice: '', draft: ''
  });
  function start() {
    const atlas = sample('Atlas Catalog', 'studio/atlas-catalog', 'layers', [
      entry('owner', 'Where did we leave off with the catalog import?'),
      entry('local', 'I checked the latest import. Three products are missing, so the catalog is still on hold.', 'receipt'),
      entry('ai', 'I’d wait for the missing products. Publishing now would leave three items out of search.', 'decision')
    ]);
    const notes = sample('Field Notes', 'studio/field-notes', 'leaf', [
      entry('owner', 'Keep my notes available when I’m offline.'),
      entry('local', 'The offline reading sample passed. All 8 saved notes opened without a connection.'),
      entry('ai', 'Editing is a separate decision. Keeping offline access read-only avoids conflicts between devices.')
    ]);
    const beacon = sample('Beacon', 'studio/beacon', 'radio', [
      entry('owner', 'What changed in the status page?'),
      entry('local', 'The sample status page now shows the last successful check for each service.'),
      entry('ai', 'Add a stale-data label so readers know when a service stops reporting.')
    ]);
    notes.unread = 1;
    return { projects: [atlas, notes, beacon], active: 0, waiting: null };
  }
  function create(state, name, repo) {
    name = name.trim();
    repo = repo.trim();
    if (!name || name.length > 40 || repo.length > 80 ||
        !/^[\w-]+\/[\w-][\w.-]*$/.test(repo)) {
      return 'Enter a project name and a sample repository like studio/harbor.';
    }
    if (state.projects.some(p => p.repo.toLowerCase() === repo.toLowerCase() ||
        p.name.toLowerCase() === name.toLowerCase())) {
      return 'Choose a different name and repository. Each belongs to one project.';
    }
    state.active = state.projects.length;
    state.projects.push(sample(name, repo, 'folder', [
      entry('local', 'Sample project ready. Add a note or outline what you want to build. No Git repository was contacted.')
    ]));
    return '';
  }
  function summary(p) {
    if (p.icon === 'layers') {
      if (!p.choice) return 'The import needs 12 products. Only 9 arrived. Wait for the other 3 for a complete catalog, or publish a partial catalog sooner.';
      return p.choice === 'wait' ? 'You chose to wait. The next step is to recover the three missing products before publishing.' :
        'You chose a partial catalog. The next step is to mark the three missing products as unavailable.';
    }
    return p.messages.filter(m => m.by === 'local')[0].text;
  }
  function decide(s, choice) {
    const p = s.projects[s.active];
    if (p.icon !== 'layers' || p.choice || !['wait','partial'].includes(choice)) return;
    p.choice = choice;
    p.messages.push(entry('owner', choice === 'wait' ? 'Wait for all 12 products.' : 'Plan a partial release with 9 products.'),
      entry('local', 'Decision saved in this demo. ' + summary(p) + ' No release was made.', 'saved'));
  }
  function post(s, text) {
    const p = s.projects[s.active];
    text = text.trim().slice(0, 1000);
    if (!text) return;
    p.messages.push(entry('owner', text));
    if (/\b(status|recap|summary|progress|left off|leave off|decision|next)\b/i.test(text)) {
      p.messages.push(entry('local', summary(p)));
    } else if (/\b(check|inspect|verify|evidence|receipt)\b/i.test(text)) {
      check(s);
    } else if (s.waiting !== null) {
      p.messages.push(entry('local', 'Note added here. AI work is paused across projects. Local checks are available.'));
    } else if (/\b(why|recommend|suggest|options|compare)\b/i.test(text)) {
      p.messages.push(entry('ai', p.messages.find(m => m.by === 'ai')?.text ||
        'Start with one observable outcome, then describe how you’ll know it works.'));
    } else {
      p.messages.push(entry('local', 'Note added to this sample conversation. Try “status” or “run a check” for a scripted reply.'));
    }
  }
  function check(s) {
    const p = s.projects[s.active];
    p.messages.push(entry('local', p.icon === 'layers' ?
      'Local check complete. The sample still contains 9 of the required 12 products.' :
      'Local check complete. This project has one conversation and one sample repository.', p.icon === 'layers' ? 'receipt' : ''));
  }
  function pause(s) {
    if (s.waiting !== null) return;
    s.waiting = s.active;
    s.projects[s.active].messages.push(entry('local',
      'Project snapshot saved. The AI brief is waiting for usage to become available. Reset time unknown.', 'pause'));
  }
  function finish(s, resume) {
    if (s.waiting === null) return;
    const p = s.projects[s.waiting];
    if (s.waiting !== s.active) p.unread++;
    s.waiting = null;
    if (resume) {
      p.messages.push(entry('local', 'Simulated capacity confirmed. I reused the saved snapshot and resumed the brief.'),
        entry('ai', summary(p), 'brief'));
    } else {
      p.messages.push(entry('local', 'Brief cancelled. The saved snapshot is still available. The usage simulation has ended.'));
    }
  }
  return { start, create, summary, decide, post, check, pause, finish };
})();
if (typeof module !== 'undefined') module.exports = Workspace;
