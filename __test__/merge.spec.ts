import { describe, expect, test } from "bun:test";

import { mergeAndSelect } from "../src/merge";
import type { Match } from "../src/types";

const m = (pattern: number, start: number, end: number): Match => {
  const length = end - start;
  if (length < 0) throw new RangeError("A match cannot end before it starts");
  return { pattern, start, end, text: "x".repeat(length) };
};

describe("mergeAndSelect", () => {
  test("empty", () => {
    expect(mergeAndSelect([])).toEqual([]);
  });

  test("single match", () => {
    const matches = [m(0, 0, 3)];
    expect(mergeAndSelect(matches)).toEqual([m(0, 0, 3)]);
  });

  test("non-overlapping preserved", () => {
    const matches = [m(0, 0, 3), m(1, 5, 8)];
    const result = mergeAndSelect(matches);
    expect(result).toHaveLength(2);
  });

  test("overlapping: longest wins", () => {
    const matches = [
      m(0, 0, 3),
      m(1, 0, 5), // longer at same position
    ];
    const result = mergeAndSelect(matches);
    expect(result).toHaveLength(1);
    expect(result[0]!.end).toBe(5);
  });

  test("equal spans use original pattern order", () => {
    expect(mergeAndSelect([m(3, 0, 3), m(1, 0, 3)])).toEqual([m(1, 0, 3)]);
  });

  test("equal zero-width spans are preserved", () => {
    expect(mergeAndSelect([m(3, 0, 0), m(1, 0, 0)])).toEqual([
      m(1, 0, 0),
      m(3, 0, 0),
    ]);
  });

  test("compacts dense overlaps in the candidate buffer", () => {
    const matches: Match[] = [];
    const expected: Match[] = [];
    for (let start = 0; start < 1024; start += 4) {
      const winner = Object.freeze(m(0, start, start + 3));
      const empty = Object.freeze(m(1, start + 3, start + 3));
      matches.push(
        m(2, start, start + 1),
        winner,
        m(3, start, start + 3),
        empty,
      );
      expected.push(winner, empty);
    }

    expect(mergeAndSelect(matches.reverse())).toBe(matches);
    expect(matches).toEqual(expected);
  });

  test("sorts by position", () => {
    const matches = [m(1, 5, 8), m(0, 0, 3)];
    const result = mergeAndSelect(matches);
    expect(result[0]!.start).toBe(0);
    expect(result[1]!.start).toBe(5);
  });

  test("greedy non-overlapping", () => {
    const matches = [
      m(0, 0, 5),
      m(1, 3, 8), // overlaps with first
      m(2, 6, 10),
    ];
    const result = mergeAndSelect(matches);
    expect(result).toHaveLength(2);
    expect(result[0]!.pattern).toBe(0);
    expect(result[1]!.pattern).toBe(2);
  });
});
