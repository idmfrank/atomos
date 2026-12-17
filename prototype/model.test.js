'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const demo = require('./model.js');

test('the opening choice is a suggestion and cannot publish or overwrite a decision', () => {
  const s = demo.start(), p = s.projects[0];
  assert.equal(p.choice, '');
  assert.match(demo.summary(p), /12.*9/);
  demo.post(s, 'Release now');
  assert.equal(p.choice, '');
  demo.decide(s, 'partial');
  demo.decide(s, 'wait');
  assert.equal(p.choice, 'partial');
  assert.equal(p.messages.filter(m => m.view === 'saved').length, 1);
  assert.match(p.messages.at(-1).text, /No release/);
});

test('returning to a project restores the same conversation', () => {
  const s = demo.start();
  demo.decide(s, 'wait');
  const saved = structuredClone(s.projects[0]);
  s.active = 1;
  demo.post(s, 'A sample note');
  assert.deepEqual(s.projects[0], saved);
  s.active = 0;
  demo.post(s, 'Where did we leave off?');
  assert.match(s.projects[0].messages.at(-1).text, /chose to wait/);
  assert.equal(s.projects[0].messages.length, saved.messages.length + 2);
});

test('a new project needs a distinct name and repository', () => {
  const s = demo.start();
  for (const repo of ['', 'x/../z', 'https://example.invalid/x', 'Studio/atlas-catalog', 'a/.']) {
    assert.ok(demo.create(s,'Test',repo));
  }
  assert.ok(demo.create(s,' beacon ','one/two'));
  assert.equal(s.active, 0);
  assert.equal(demo.create(s,'Harbor','studio/harbor'),'');
  assert.equal(s.active, 3);
  assert.equal(s.projects[3].messages.length, 1);
});

test('shared pause allows independent work and preserves the original task', () => {
  const s = demo.start();
  demo.pause(s);
  s.active = 2;
  demo.pause(s);
  assert.equal(s.waiting, 0);
  const p = s.projects[2];
  demo.post(s, 'What do you recommend?');
  assert.equal(p.messages.at(-1).by, 'local');
  assert.match(p.messages.at(-1).text, /paused/);
  demo.check(s);
  assert.match(p.messages.at(-1).text, /Local check complete/);
  const saved = structuredClone(p);
  demo.finish(s, true);
  demo.finish(s, true);
  assert.deepEqual(p,saved);
  assert.equal(s.active, 2);
  assert.equal(s.projects[0].messages.filter(m => m.view === 'brief').length, 1);
  assert.equal(s.projects[0].unread, 1);
});

test('a cancelled brief cannot resume', () => {
  const s = demo.start();
  demo.pause(s);
  demo.finish(s, false);
  demo.finish(s, true);
  assert.match(s.projects[0].messages.at(-1).text, /cancelled/);
  assert.equal(s.waiting, null);
  assert.equal(s.projects[0].messages.some(m => m.view === 'brief'), false);
});

test('deterministic suggestions, bounded input and read-only evidence', () => {
  const s = demo.start(), p = s.projects[0];
  demo.post(s,'Why?');
  assert.equal(p.messages.at(-1).by, 'ai');
  demo.post(s,'Run a check');
  assert.equal(p.messages.at(-1).view, 'receipt');
  demo.post(s,'a'.repeat(2000));
  assert.equal(p.messages.at(-2).text.length, 1000);
  assert.equal(p.choice, '');
});
