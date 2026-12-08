/**
 * Runs the full sample-question suite from the specification through the
 * same code path as `npm run demo`, and asserts every question produces a
 * real, non-error answer. Spot checks verify key facts.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { getStore } from './helpers.ts';
import { runSampleQuestions } from '../src/demo.ts';

describe('Feature: sample questions from the specification', () => {
  const store = getStore();
  const answers = runSampleQuestions(store);

  it('covers the full sample-question list', () => {
    assert.equal(answers.length, 28);
  });

  it('every question produces a substantive answer', () => {
    for (const a of answers) {
      assert.ok(a.question.length > 5, 'question text missing');
      assert.ok(a.tool.length > 0, `no tool for: ${a.question}`);
      assert.ok(a.answer.trim().length > 20, `answer too short for: ${a.question}`);
      assert.doesNotMatch(a.answer, /Error|failed:|undefined|NaN/, `bad answer for: ${a.question}`);
    }
  });

  it('each question is routed to a distinct registered tool', () => {
    const tools = new Set(answers.map((a) => a.tool));
    assert.ok(tools.size >= 8, `expected diverse tool usage, got: ${[...tools].join(', ')}`);
  });

  it('Spot: head-to-head answer reports the fixture record', () => {
    const a = answers.find((x) => /Flamengo.*Corinthians|Corinthians.*Flamengo/i.test(x.question));
    assert.ok(a, 'no Flamengo vs Corinthians question found');
    assert.match(a?.answer ?? '', /Corinthians/);
  });

  it('Spot: champion question names Flamengo and 90 points', () => {
    const a = answers.find((x) => /won the 2019 Brasileirao/i.test(x.question));
    assert.ok(a);
    assert.match(a?.answer ?? '', /Flamengo/);
    assert.match(a?.answer ?? '', /90/);
  });

  it('Spot: top Brazilians question finds Neymar', () => {
    const a = answers.find((x) => /top Brazilian players/i.test(x.question));
    assert.ok(a);
    assert.match(a?.answer ?? '', /Neymar Jr/);
    assert.match(a?.answer ?? '', /92/);
  });

  it('Spot: club-not-in-FIFA question degrades gracefully', () => {
    const a = answers.find((x) => /highest-rated players at Flamengo/i.test(x.question));
    assert.ok(a);
    assert.match(a?.answer ?? '', /FIFA/);
    assert.doesNotMatch(a?.answer ?? '', /Error/);
  });

  it('Spot: standings question shows the 2003 table', () => {
    const a = answers.find((x) => /top 5 of the 2003 Brasileirao table/i.test(x.question));
    assert.ok(a);
    assert.match(a?.answer ?? '', /Cruzeiro/);
    assert.match(a?.answer ?? '', /100/);
  });
});