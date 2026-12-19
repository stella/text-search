import type { Match } from "./types";

/**
 * Merge matches from multiple engines, sort by
 * position, and select non-overlapping (longest
 * first at ties). Same algorithm as regex-set's
 * internal select_non_overlapping.
 */
export function mergeAndSelect(matches: Match[]): Match[] {
  if (matches.length <= 1) return matches;

  // Sort: start ascending, longest first at ties,
  // then original pattern order.
  matches.sort((a, b) => {
    if (a.start !== b.start) {
      return a.start - b.start;
    }
    return b.end - a.end || a.pattern - b.pattern;
  });

  // The write cursor never passes the current candidate. A selected
  // nonempty span excludes its duplicates, while empty spans can repeat.
  let selected = 0;
  let lastEnd = 0;
  for (const match of matches) {
    if (match.start < lastEnd) continue;
    matches[selected++] = match;
    lastEnd = match.end;
  }
  matches.length = selected;
  return matches;
}
