const test = require('node:test');
const assert = require('node:assert/strict');
const FnGesture = require('../mac/fn-gesture');

function actions(events, handsFree = true) {
  const fn = new FnGesture();
  return events.map(([event, time]) => fn.edge(event, time, handsFree)).filter(Boolean);
}

test('holding for several seconds starts once and finishes on release', () => {
  assert.deepEqual(actions([['up', 0], ['down', 1], ['down', 2], ['up', 6000], ['up', 6010]]), ['start', 'finish']);
});

test('double tap locks, then one tap finishes', () => {
  assert.deepEqual(actions([['down', 0], ['up', 90], ['down', 200], ['up', 265], ['down', 2000], ['up', 2060]]),
    ['start', 'cancel', 'start', 'locked', 'finish']);
});

test('a late second tap or a cancelled Fn chord cannot lock the microphone', () => {
  assert.deepEqual(actions([['down', 0], ['up', 50], ['down', 600], ['up', 680], ['down', 800], ['reset', 810], ['up', 830], ['down', 950], ['up', 980]]),
    ['start', 'cancel', 'start', 'cancel', 'start', 'cancel', 'start', 'cancel']);
});

test('hands-free off always ends capture on key up', () => {
  assert.deepEqual(actions([['down', 0], ['up', 80], ['down', 155], ['up', 220]], false),
    ['start', 'finish', 'start', 'finish']);
});

test('sleep or a disabled event tap cancels a hands-free session', () => {
  assert.deepEqual(actions([['down', 0], ['up', 80], ['down', 150], ['up', 200], ['reset', 900], ['down', 4000], ['up', 5000]]),
    ['start', 'cancel', 'start', 'locked', 'cancel', 'start', 'finish']);
});
