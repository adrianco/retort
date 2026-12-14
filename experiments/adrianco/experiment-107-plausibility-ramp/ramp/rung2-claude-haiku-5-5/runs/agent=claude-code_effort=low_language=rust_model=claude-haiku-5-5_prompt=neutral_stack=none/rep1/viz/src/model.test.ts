import { test } from "node:test";
import { strict as assert } from "node:assert";
import {
  decodeVerdict,
  flagNames,
  isHazardous,
  laneIndex,
  nodeForSignal,
  parseEvent,
  seriesInfo,
} from "./model.js";

test("decodeVerdict reads the 16-byte little-endian layout", () => {
  const bytes = [
    0xab, // confidence
    0x02, // action: dedup
    0x05, 0x00, // flags: MISSING | OVERFLOW
    0x03, 0x00, 0x00, 0x00, // suppressed
    0x10, 0x00, 0x00, 0x00, // lag_ms
    0x01, // format_version
    0x00, // rung
    0x02, 0x01, // threshold_version = 0x0102
  ];
  const hex = bytes.map((x) => x.toString(16).padStart(2, "0")).join("");
  assert.deepEqual(decodeVerdict(hex), {
    confidence: 0xab,
    action: 2,
    flags: 0x0005,
    suppressed: 3,
    lagMs: 16,
    formatVersion: 1,
    rung: 0,
    thresholdVersion: 0x0102,
  });
});

test("decodeVerdict rejects malformed strings", () => {
  assert.equal(decodeVerdict("abc"), null);
  assert.equal(decodeVerdict("zz".repeat(16)), null);
  assert.equal(decodeVerdict("AB".repeat(16)), null);
});

test("flagNames lists set bits by name", () => {
  assert.deepEqual(flagNames(0x0005), ["MISSING", "OVERFLOW"]);
  assert.deepEqual(flagNames(0), []);
  assert.deepEqual(flagNames(1 << 15), ["bit15"]);
});

test("isHazardous ignores the UNCHECKED and SUMMARISED markers", () => {
  assert.equal(isHazardous(0), false);
  assert.equal(isHazardous(1 << 10), false);
  assert.equal(isHazardous(1 << 11), false);
  assert.equal(isHazardous(1 << 3), true);
});

test("seriesInfo inverts series_id(z, s) = z*3 + s + 1", () => {
  assert.deepEqual(seriesInfo(1), { zone: "a", signal: "api.requests" });
  assert.deepEqual(seriesInfo(5), { zone: "b", signal: "api.latency_ms" });
  assert.deepEqual(seriesInfo(9), { zone: "c", signal: "payment.errors" });
  assert.equal(seriesInfo(10), null);
  assert.equal(seriesInfo(0), null);
});

test("nodeForSignal maps signals onto the topology", () => {
  assert.equal(nodeForSignal("api.requests"), "customer");
  assert.equal(nodeForSignal("api.latency_ms"), "api");
  assert.equal(nodeForSignal("payment.errors"), "payment");
  assert.equal(nodeForSignal("other"), null);
});

test("laneIndex is zone-major", () => {
  assert.equal(laneIndex("a", "api.requests"), 0);
  assert.equal(laneIndex("b", "api.latency_ms"), 4);
  assert.equal(laneIndex("c", "payment.errors"), 8);
  assert.equal(laneIndex("x", "api.requests"), -1);
});

test("parseEvent accepts known kinds and rejects the rest", () => {
  assert.equal(parseEvent('{"kind":"record","data":{"series":1}}')?.kind, "record");
  assert.equal(parseEvent('{"kind":"end","data":null}')?.kind, "end");
  assert.equal(parseEvent('{"kind":"bogus"}'), null);
  assert.equal(parseEvent("not json"), null);
  assert.equal(parseEvent("42"), null);
});
