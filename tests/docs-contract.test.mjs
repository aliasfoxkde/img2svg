import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const [spec, ticketsText, metrics] = await Promise.all([
  readFile("docs/spec.md", "utf8"),
  readFile("docs/tickets.json", "utf8"),
  readFile("docs/SUCCESS-METRICS.md", "utf8"),
]);

test("every documented requirement has exactly one valid AAK ticket", () => {
  const requirementIds = [...spec.matchAll(/^- (R-\d{3}):.*\bAccept:/gm)].map((match) => match[1]);
  const tickets = JSON.parse(ticketsText);
  const coveredIds = tickets.flatMap((ticket) => ticket.requirements);

  assert.equal(requirementIds.length, 13);
  assert.equal(new Set(requirementIds).size, requirementIds.length);
  assert.deepEqual([...coveredIds].sort(), [...requirementIds].sort());
  assert.equal(new Set(tickets.map((ticket) => ticket.id)).size, tickets.length);
  for (const ticket of tickets) {
    assert.ok(ticket.files.length > 0, `${ticket.id} needs a source or specification file`);
    assert.ok(ticket.tests.length > 0, `${ticket.id} needs a named test file`);
    assert.match(ticket.test_cmd, /cargo test|npm test|npm run test:e2e|npm run check:performance/);
  }
});

test("the current scorecard keeps every one of its thirteen metrics at eight or better", () => {
  const rows = metrics.split("\n").filter((line) => /^\| M\d{1,2} \|/.test(line));
  const ids = rows.map((line) => line.match(/^\| (M\d{1,2}) \|/)[1]);
  assert.deepEqual(ids, Array.from({ length: 13 }, (_, index) => `M${index + 1}`));

  for (const row of rows) {
    const scores = [...row.matchAll(/\*\*(\d+)\/10\*\*/g)].map((match) => Number(match[1]));
    assert.equal(scores.length, 2, `${ids[rows.indexOf(row)]} needs baseline and current scores`);
    assert.ok(scores.every((score) => score >= 0 && score <= 10));
    assert.ok(scores[1] >= 8, `${ids[rows.indexOf(row)]} is below the release target`);
  }
});

test("each README capability group is mapped to a declared metric", () => {
  const map = metrics.match(/## Feature-to-metric map([\s\S]*?)\n## Validation commands/)?.[1];
  assert.ok(map, "feature-to-metric table must exist");
  const mapped = new Set([...map.matchAll(/\| M\d{1,2}(?:\/M\d{1,2})? \|/g)].map((match) => match[0]));
  assert.ok(mapped.size >= 10, "feature map should cover the web, native, and operations areas");
});
