#![allow(
  clippy::expect_used,
  clippy::missing_assert_message,
  clippy::unwrap_used
)]

use proptest::strategy::Just;
use proptest::test_runner::Config as ProptestConfig;
use stella_text_search_core::{
  EngineKind, Error, FuzzyDistance, FuzzyMetric, FuzzyPattern, LiteralPattern,
  OverlapStrategy, PatternEntry, PreparedArtifactPolicy,
  PreparedTextSearchArtifacts, RegexArtifactPolicy, RegexPattern, TextSearch,
  TextSearchOptions, classify_patterns, count_alternations,
};

const SPLIT_LITERAL_FIXTURE_CHUNK_SIZE: usize = 100_000;
const SPLIT_LITERAL_FIXTURE_SIZE: usize = SPLIT_LITERAL_FIXTURE_CHUNK_SIZE + 1;
const SPLIT_LITERAL_FIXTURE_CHUNK_PATTERN: u32 = 100_000;

// The merge behavior from main before equal non-empty spans were collapsed.
fn main_merge_and_select(
  mut matches: Vec<stella_text_search_core::Match>,
) -> Vec<stella_text_search_core::Match> {
  if matches.len() <= 1 {
    return matches;
  }
  matches.sort_by(|left, right| {
    left
      .start
      .cmp(&right.start)
      .then_with(|| {
        let left_len = left.end.saturating_sub(left.start);
        let right_len = right.end.saturating_sub(right.start);
        right_len.cmp(&left_len)
      })
      .then_with(|| left.pattern.cmp(&right.pattern))
  });

  let mut selected = Vec::new();
  let mut last_end = 0;
  for found in matches {
    if found.start >= last_end {
      last_end = found.end;
      selected.push(found);
    }
  }
  selected
}

#[test]
fn options_builder_preserves_defaults_and_overrides() {
  assert_eq!(
    TextSearchOptions::builder().build(),
    TextSearchOptions::default()
  );

  let options = TextSearchOptions::builder()
    .regex_chunk_size(128)
    .regex_artifact_policy(RegexArtifactPolicy::Omit)
    .fuzzy_metric(FuzzyMetric::DamerauLevenshtein)
    .overlap_strategy(OverlapStrategy::All)
    .build();

  assert!(options.unicode_boundaries);
  assert!(!options.whole_words);
  assert_eq!(options.max_alternations, 50);
  assert_eq!(options.regex_chunk_size, Some(128));
  assert_eq!(options.regex_artifact_policy, RegexArtifactPolicy::Omit);
  assert_eq!(options.fuzzy_metric, FuzzyMetric::DamerauLevenshtein);
  assert_eq!(options.overlap_strategy, OverlapStrategy::All);
  assert!(!options.normalize_diacritics);
  assert!(!options.case_insensitive);
  assert!(!options.all_literal);
}

#[test]
fn ascii_whole_word_filtering_precedes_longest_selection() {
  let search = TextSearch::new(
    vec![PatternEntry::from("a"), PatternEntry::from("a b")],
    TextSearchOptions {
      all_literal: true,
      whole_words: true,
      unicode_boundaries: false,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  assert_eq!(
    search
      .find_iter("a bc")
      .unwrap()
      .iter()
      .map(|found| found.text.as_str())
      .collect::<Vec<_>>(),
    vec!["a"]
  );
}

#[test]
fn routes_literal_regex_and_fuzzy_patterns() {
  let search = TextSearch::new(
    vec![
      PatternEntry::from("literal"),
      PatternEntry::Fuzzy(FuzzyPattern::new("Novak", FuzzyDistance::Exact(1))),
      PatternEntry::from(r"\d+"),
    ],
    TextSearchOptions::default(),
  )
  .unwrap();

  let matches = search.find_iter("literal Novok 123").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| found.pattern)
      .collect::<Vec<_>>(),
    vec![0, 1, 2]
  );
  assert_eq!(matches.get(1).and_then(|found| found.distance), Some(1));
}

#[test]
fn named_patterns_and_original_indexes_survive_routing() {
  let mut regex = RegexPattern::new(r"\d+");
  regex.name = Some(String::from("number"));
  let mut literal = LiteralPattern::new("Acme");
  literal.name = Some(String::from("org"));

  let search = TextSearch::new(
    vec![
      PatternEntry::Regex(regex),
      PatternEntry::Literal(literal),
      PatternEntry::from("unused"),
    ],
    TextSearchOptions::default(),
  )
  .unwrap();

  let matches = search.find_iter("Acme 42").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.name.as_deref(), found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![(1, Some("org"), "Acme"), (0, Some("number"), "42")]
  );
}

#[test]
fn which_match_and_replace_all_use_original_indexes() {
  let search = TextSearch::new(
    vec![PatternEntry::from("foo"), PatternEntry::from("bar")],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert_eq!(search.which_match("foo").unwrap(), vec![0]);
  assert_eq!(
    search
      .replace_all("foo bar", &[String::from("x"), String::from("y")])
      .unwrap(),
    "x y"
  );
}

#[test]
fn find_iter_reports_byte_offsets_with_utf16_edge_variant() {
  // `ä` is 2 UTF-8 bytes but 1 UTF-16 code unit, so the two units diverge.
  let search = TextSearch::new(
    vec![PatternEntry::from("b")],
    TextSearchOptions::default(),
  )
  .unwrap();

  let bytes = search.find_iter("äb").unwrap();
  let found = bytes.first().unwrap();
  assert_eq!((found.start, found.end), (2, 3));
  assert_eq!(found.text, "b");
  // Byte offsets index the haystack directly.
  let start = usize::try_from(found.start).unwrap();
  let end = usize::try_from(found.end).unwrap();
  assert_eq!("äb".get(start..end), Some("b"));

  let utf16 = search.find_iter_utf16("äb").unwrap();
  let found16 = utf16.first().unwrap();
  assert_eq!((found16.start, found16.end), (1, 2));
  assert_eq!(found16.text, "b");
}

#[test]
fn overlapping_utf16_matches_index_the_original_text() {
  let search = TextSearch::new(
    ["😀", "😀e\u{301}東京", "e", "東京", "京😀"].map(PatternEntry::from),
    TextSearchOptions {
      overlap_strategy: OverlapStrategy::All,
      all_literal: true,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();
  let text = "😀e\u{301}東京".repeat(32);
  let bytes = search.find_iter(&text).unwrap();
  let units = search.find_iter_utf16(&text).unwrap();
  // Four matches per repetition and one crossing each pair of repetitions.
  assert_eq!(bytes.len(), 159);
  assert_eq!(bytes.len(), units.len());
  for (found, converted) in bytes.iter().zip(&units) {
    assert_eq!(found.pattern, converted.pattern);
    assert_eq!(found.text, converted.text);
    for (offset, actual) in
      [(found.start, converted.start), (found.end, converted.end)]
    {
      let prefix = text.get(..usize::try_from(offset).unwrap()).unwrap();
      assert_eq!(
        usize::try_from(actual).unwrap(),
        prefix.encode_utf16().count()
      );
    }
  }
}

#[test]
fn replace_all_slices_multibyte_haystack_by_bytes() {
  let search = TextSearch::new(
    vec![PatternEntry::from("ö")],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert_eq!(
    search.replace_all("aöb", &[String::from("X")]).unwrap(),
    "aXb"
  );
}

#[test]
fn prepared_artifacts_match_direct_search() {
  let mut literal = LiteralPattern::new("Alice");
  literal.name = Some(String::from("person"));
  let patterns = vec![
    PatternEntry::Literal(literal),
    PatternEntry::from(r"\d+"),
    PatternEntry::from("signed"),
  ];
  let options = TextSearchOptions {
    case_insensitive: true,
    whole_words: true,
    ..TextSearchOptions::default()
  };

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert!(
    !artifacts.aho_automata.is_empty(),
    "literal engines should produce prepared Aho artifacts"
  );
  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  let haystack = "Alice signed 123";

  assert_eq!(
    prepared.find_iter(haystack).unwrap(),
    direct.find_iter(haystack).unwrap()
  );
  assert_eq!(
    prepared.which_match(haystack).unwrap(),
    direct.which_match(haystack).unwrap()
  );
}

#[test]
fn prepared_build_stats_report_internal_regex_slots() {
  let patterns = vec![
    PatternEntry::Regex(RegexPattern::new(r"\b[A-Z]{2}\d{4}\b")),
    PatternEntry::Regex(RegexPattern::new(r"\b[A-Z]{3}\d{3}\b")),
  ];
  let artifacts = TextSearch::prepare_artifacts(
    patterns.clone(),
    TextSearchOptions::default(),
  )
  .unwrap();

  let result = TextSearch::with_prepared_artifacts_build_stats(
    patterns,
    TextSearchOptions::default(),
    &artifacts,
  )
  .unwrap();
  let regex_stats = result
    .stats
    .iter()
    .filter(|stat| stat.engine == EngineKind::Regex)
    .collect::<Vec<_>>();

  assert_ne!(
    regex_stats,
    Vec::<&stella_text_search_core::BuildStats>::new()
  );
  assert_eq!(
    regex_stats
      .iter()
      .map(|stat| stat.pattern_count)
      .sum::<usize>(),
    2
  );
  assert!(regex_stats.iter().any(|stat| {
    stat.regex_artifact_count > 0 && stat.regex_artifact_bytes > 0
  }));
}

#[test]
fn long_multi_slot_regex_search_preserves_match_order() {
  let mut patterns = Vec::new();
  for index in 0..6 {
    let mut pattern = RegexPattern::new(format!(r"TOKEN{index}-\d+"));
    pattern.lazy = true;
    patterns.push(PatternEntry::Regex(pattern));
  }
  let search = TextSearch::new(patterns, TextSearchOptions::default()).unwrap();
  assert_eq!(search.engine_stats().regex_slots, 6);

  let haystack = format!(
    "{} TOKEN3-42 {} TOKEN0-9 {} TOKEN5-77",
    "x".repeat(33_000),
    "y".repeat(128),
    "z".repeat(128),
  );

  let matches = search.find_iter(&haystack).unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![(3, "TOKEN3-42"), (0, "TOKEN0-9"), (5, "TOKEN5-77")]
  );
}

#[test]
fn prepared_artifacts_capture_regex_sets() {
  let mut account = RegexPattern::new(r"ACC-\d{3}");
  account.name = Some(String::from("account"));
  let patterns = vec![
    PatternEntry::from("Alice"),
    PatternEntry::Regex(account),
    PatternEntry::from(r"\b\d{4}-\d{2}-\d{2}\b"),
  ];
  let options = TextSearchOptions {
    case_insensitive: true,
    whole_words: true,
    ..TextSearchOptions::default()
  };

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert!(
    !artifacts.regex_sets.is_empty(),
    "regex engines should produce prepared regex artifacts"
  );

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  let haystack = "alice ACC-123 signed 2026-06-26";

  assert_eq!(
    prepared.find_iter(haystack).unwrap(),
    direct.find_iter(haystack).unwrap()
  );
  assert_eq!(
    prepared
      .replace_all(
        haystack,
        &[
          String::from("[PERSON]"),
          String::from("[ACCOUNT]"),
          String::from("[DATE]"),
        ],
      )
      .unwrap(),
    direct
      .replace_all(
        haystack,
        &[
          String::from("[PERSON]"),
          String::from("[ACCOUNT]"),
          String::from("[DATE]"),
        ],
      )
      .unwrap()
  );
}

#[test]
fn prepared_artifacts_capture_lazy_regex_sets() {
  let mut regex = RegexPattern::new(r"token-\d+");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("token"));
  regex.prefilter_regex = Some(String::from(r"\d+"));
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions::default();

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_eq!(
    artifacts.regex_sets.len(),
    2,
    "lazy regex with a regex prefilter should prepare both regex sets"
  );

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();

  assert_eq!(
    prepared.find_iter("token-42").unwrap(),
    direct.find_iter("token-42").unwrap()
  );
  assert!(!prepared.is_match("token").unwrap());
}

#[test]
fn small_lazy_prefilters_stay_inline_in_prepared_artifacts() {
  let mut regex = RegexPattern::new(
    r"(?i)\boddíl[^\S\n]+[A-Z][^\S\n]*,[^\S\n]*vložka[^\S\n]+\d{1,6}\b",
  );
  regex.lazy = true;
  regex.prefilter_any.push(String::from("oddíl"));
  regex.prefilter_any.push(String::from("vložka"));
  regex.prefilter_case_insensitive = Some(true);
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions::default();

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();

  assert_eq!(artifacts.aho_automata.len(), 0);
  assert_eq!(artifacts.regex_sets.len(), 1);

  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();

  assert!(prepared.is_match("ODDÍL C, VLOŽKA 334648").unwrap());
  assert!(!prepared.is_match("plain contract text").unwrap());
}

#[test]
fn prepared_artifacts_preserve_ascii_boundaries() {
  let patterns = vec![PatternEntry::from("idea")];
  let options = TextSearchOptions {
    all_literal: true,
    whole_words: true,
    unicode_boundaries: false,
    ..TextSearchOptions::default()
  };
  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  let search =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();

  let matches = search.find_iter("нетidea").unwrap();
  assert_eq!(matches.len(), 1);
  assert_eq!(
    matches
      .first()
      .map(|found| (found.start, found.end, found.text.as_str())),
    Some((6, 10, "idea"))
  );
  assert!(
    search.find_iter("xidea").unwrap().is_empty(),
    "ASCII boundary mode should reject ASCII word neighbors"
  );
}

#[test]
fn prepared_artifacts_reject_missing_extra_and_mismatched_aho() {
  let options = TextSearchOptions {
    all_literal: true,
    ..TextSearchOptions::default()
  };
  let base_patterns = vec![PatternEntry::from("alpha")];
  let artifacts =
    TextSearch::prepare_artifacts(base_patterns.clone(), options).unwrap();
  let empty_artifacts = PreparedTextSearchArtifacts::default();

  let missing = TextSearch::with_prepared_artifacts(
    base_patterns.clone(),
    options,
    &empty_artifacts,
  );
  assert!(
    matches!(missing, Err(Error::PreparedAhoArtifactMissing { .. })),
    "missing prepared Aho artifact should fail"
  );

  let mut extra = artifacts.clone();
  let duplicate = artifacts.aho_automata.first().unwrap().clone();
  extra.aho_automata.push(duplicate);
  let extra_result =
    TextSearch::with_prepared_artifacts(base_patterns, options, &extra);
  assert!(
    matches!(
      extra_result,
      Err(Error::PreparedAhoArtifactCountMismatch { .. })
    ),
    "extra prepared Aho artifact should fail"
  );
}

#[test]
fn prepared_artifacts_reject_stale_same_count_aho() {
  let options = TextSearchOptions {
    all_literal: true,
    ..TextSearchOptions::default()
  };
  let artifacts =
    TextSearch::prepare_artifacts(vec![PatternEntry::from("alpha")], options)
      .unwrap();

  let stale = TextSearch::with_prepared_artifacts(
    vec![PatternEntry::from("beta")],
    options,
    &artifacts,
  );
  assert!(
    matches!(stale, Err(Error::PreparedAhoFingerprintMismatch { .. })),
    "same-count stale prepared Aho artifacts should fail"
  );

  let mismatched_count = TextSearch::with_prepared_artifacts(
    vec![PatternEntry::from("alpha"), PatternEntry::from("beta")],
    options,
    &artifacts,
  );
  assert!(
    matches!(
      mismatched_count,
      Err(Error::PreparedAhoPatternCountMismatch { .. })
    ),
    "wrong prepared Aho pattern count should fail"
  );
}

#[test]
fn prepared_artifacts_reject_missing_extra_and_stale_regex() {
  let options = TextSearchOptions::default();
  let patterns = vec![PatternEntry::from(r"\d+")];
  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_eq!(artifacts.regex_sets.len(), 1);

  let mut missing = artifacts.clone();
  missing.regex_sets.clear();
  let missing_result =
    TextSearch::with_prepared_artifacts(patterns.clone(), options, &missing);
  assert!(
    matches!(
      missing_result,
      Err(Error::PreparedRegexArtifactMissing { .. })
    ),
    "missing prepared regex artifact should fail"
  );

  let mut extra = artifacts.clone();
  let duplicate = artifacts.regex_sets.first().unwrap().clone();
  extra.regex_sets.push(duplicate);
  let extra_result =
    TextSearch::with_prepared_artifacts(patterns, options, &extra);
  assert!(
    matches!(
      extra_result,
      Err(Error::PreparedRegexArtifactCountMismatch { .. })
    ),
    "extra prepared regex artifact should fail"
  );

  let stale = TextSearch::with_prepared_artifacts(
    vec![PatternEntry::from(r"[a-z]+")],
    options,
    &artifacts,
  );
  assert!(
    matches!(stale, Err(Error::BuildRegex(_))),
    "same-count stale prepared regex artifacts should fail"
  );
}

#[test]
fn prepared_artifacts_roundtrip_bytes() {
  let options = TextSearchOptions {
    all_literal: true,
    case_insensitive: true,
    whole_words: true,
    ..TextSearchOptions::default()
  };
  let patterns = vec![PatternEntry::from("alpha"), PatternEntry::from("beta")];
  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  let bytes = artifacts.to_bytes().unwrap();
  let decoded = PreparedTextSearchArtifacts::from_bytes(&bytes).unwrap();

  assert_eq!(decoded, artifacts);

  let search =
    TextSearch::with_prepared_artifacts(patterns, options, &decoded).unwrap();
  assert_eq!(search.find_iter("alpha beta").unwrap().len(), 2);
}

#[test]
fn prepared_artifacts_reject_empty_literal_patterns() {
  let error = TextSearch::prepare_artifacts(
    vec![PatternEntry::from("")],
    TextSearchOptions {
      all_literal: true,
      ..TextSearchOptions::default()
    },
  )
  .unwrap_err();
  assert_eq!(
    error,
    Error::EmptyPattern {
      index: 0,
      name: None
    }
  );
}

proptest::proptest! {
  #![proptest_config(ProptestConfig::with_cases(96))]

  #[test]
  fn prepared_artifact_roundtrip_matches_fresh_search(
    pattern_kinds in proptest::collection::vec(0_u8..8, 0..10),
    haystack_chars in proptest::collection::vec(
      proptest::prop_oneof![
        Just('a'),
        Just('b'),
        Just(' '),
        Just('é'),
        Just('界'),
        Just('😀'),
      ],
      0..32,
    ),
    overlap_all in proptest::prop_oneof![Just(false), Just(true)],
    whole_words in proptest::prop_oneof![Just(false), Just(true)],
    unicode_boundaries in proptest::prop_oneof![Just(false), Just(true)],
  ) {
    let patterns = pattern_kinds
      .iter()
      .map(|kind| match kind {
        0 | 1 => PatternEntry::Literal(LiteralPattern::new("b")),
        2 => PatternEntry::Literal(LiteralPattern::new("a")),
        3 => PatternEntry::Literal(LiteralPattern::new("é")),
        4 => PatternEntry::Literal(LiteralPattern::new("界")),
        5 => PatternEntry::Regex(RegexPattern::new("a+")),
        6 => PatternEntry::Regex(RegexPattern::new("(?:é|界)")),
        _ => PatternEntry::Literal(LiteralPattern::new("😀")),
      })
      .collect::<Vec<_>>();
    let all_literal = pattern_kinds.iter().all(|kind| !matches!(kind, 5 | 6));
    let haystack = haystack_chars.iter().collect::<String>();
    let overlap_strategy = if overlap_all {
      OverlapStrategy::All
    } else {
      OverlapStrategy::Longest
    };
    let options = TextSearchOptions {
      overlap_strategy,
      whole_words,
      unicode_boundaries,
      ..TextSearchOptions::default()
    };
    let fresh = TextSearch::new(patterns.clone(), options).unwrap();
    let bytes = TextSearch::prepare_artifacts(patterns.clone(), options)
      .unwrap()
      .to_bytes()
      .unwrap();
    let artifacts = PreparedTextSearchArtifacts::from_bytes(&bytes).unwrap();
    let loaded =
      TextSearch::with_prepared_artifacts(patterns, options, &artifacts)
        .unwrap();
    let replacements = pattern_kinds
      .iter()
      .enumerate()
      .map(|(index, _)| format!("<{index}>"))
      .collect::<Vec<_>>();
    let fresh_matches = fresh.find_iter(&haystack).unwrap();
    let loaded_matches = loaded.find_iter(&haystack).unwrap();

    proptest::prop_assert_eq!(
      &loaded_matches,
      &fresh_matches,
    );
    proptest::prop_assert_eq!(
      fresh.is_match(&haystack).unwrap(),
      !fresh_matches.is_empty(),
    );
    proptest::prop_assert_eq!(
      loaded.is_match(&haystack).unwrap(),
      !loaded_matches.is_empty(),
    );
    proptest::prop_assert_eq!(
      loaded.replace_all(&haystack, &replacements).unwrap(),
      fresh.replace_all(&haystack, &replacements).unwrap(),
    );
    if all_literal {
      let all_literal_options = TextSearchOptions { all_literal: true, ..options };
      let identity_patterns = pattern_kinds
        .iter()
        .map(|kind| match kind {
          0 | 1 => PatternEntry::from("b"),
          2 => PatternEntry::from("a"),
          3 => PatternEntry::from("é"),
          4 => PatternEntry::from("界"),
          _ => PatternEntry::from("😀"),
        })
        .collect::<Vec<_>>();
      let all_literal_artifacts = TextSearch::prepare_artifacts(
        identity_patterns,
        all_literal_options,
      ).unwrap();
      let loaded_without_patterns = TextSearch::with_prepared_all_literal_artifacts(
        all_literal_options,
        &all_literal_artifacts,
      ).unwrap();
      let loaded_without_patterns_matches =
        loaded_without_patterns.find_iter(&haystack).unwrap();
      proptest::prop_assert_eq!(
        &loaded_without_patterns_matches,
        &fresh_matches,
      );
      proptest::prop_assert_eq!(
        loaded_without_patterns.is_match(&haystack).unwrap(),
        !loaded_without_patterns_matches.is_empty(),
      );
      proptest::prop_assert_eq!(
        loaded_without_patterns.replace_all(&haystack, &replacements).unwrap(),
        fresh.replace_all(&haystack, &replacements).unwrap(),
      );
    }
  }
}

#[test]
fn prepared_regex_artifacts_roundtrip_bytes() {
  let options = TextSearchOptions {
    case_insensitive: true,
    whole_words: true,
    ..TextSearchOptions::default()
  };
  let patterns = vec![
    PatternEntry::from(r"\b[A-Z]{2}-\d{4}\b"),
    PatternEntry::from("approved"),
  ];
  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_ne!(
    artifacts.regex_sets,
    Vec::<stella_text_search_core::PreparedRegexArtifact>::new()
  );

  let bytes = artifacts.to_bytes().unwrap();
  let decoded = PreparedTextSearchArtifacts::from_bytes(&bytes).unwrap();
  assert_eq!(decoded, artifacts);

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &decoded).unwrap();
  assert_eq!(
    prepared.find_iter("AB-1234 approved").unwrap(),
    direct.find_iter("AB-1234 approved").unwrap()
  );
}

#[test]
fn prepared_lazy_regex_artifacts_can_be_omitted() {
  let mut regex = RegexPattern::new(r"\bTicket-\d{4}\b");
  regex.lazy = true;
  regex.prefilter_any = vec![String::from("Ticket-")];
  regex.prepared_artifact_policy = PreparedArtifactPolicy::Omit;
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions::default();

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_ne!(
    artifacts.regex_sets,
    Vec::<stella_text_search_core::PreparedRegexArtifact>::new()
  );
  assert!(
    artifacts
      .regex_sets
      .iter()
      .all(|artifact| artifact.bytes.is_empty())
  );

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();

  assert_eq!(
    prepared.find_iter("Ticket-1234").unwrap(),
    direct.find_iter("Ticket-1234").unwrap()
  );
  assert_eq!(
    prepared.find_iter("Invoice-1234").unwrap(),
    Vec::<stella_text_search_core::Match>::new()
  );
}

#[test]
fn prepared_lazy_prefilter_regex_artifacts_can_be_omitted() {
  let mut regex = RegexPattern::new(r"\bTicket-\d{4}\b");
  regex.lazy = true;
  regex.prefilter_any = vec![String::from("Ticket-")];
  regex.prefilter_regex = Some(String::from(r"\d{4}"));
  regex.prepared_artifact_policy = PreparedArtifactPolicy::Omit;
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions::default();

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_eq!(artifacts.regex_sets.len(), 2);
  assert!(
    artifacts
      .regex_sets
      .iter()
      .all(|artifact| artifact.bytes.is_empty())
  );

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();

  assert_eq!(
    prepared.find_iter("Ticket-1234").unwrap(),
    direct.find_iter("Ticket-1234").unwrap()
  );
  assert_eq!(
    prepared.find_iter("Ticket-abcd").unwrap(),
    Vec::<stella_text_search_core::Match>::new()
  );
}

#[test]
fn prepared_lazy_regex_artifacts_can_be_omitted_by_default() {
  let mut regex = RegexPattern::new(r"\bCase-\d{4}\b");
  regex.lazy = true;
  regex.prefilter_any = vec![String::from("Case-")];
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions {
    regex_artifact_policy: RegexArtifactPolicy::Omit,
    ..TextSearchOptions::default()
  };

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_ne!(
    artifacts.regex_sets,
    Vec::<stella_text_search_core::PreparedRegexArtifact>::new()
  );
  assert!(
    artifacts
      .regex_sets
      .iter()
      .all(|artifact| artifact.bytes.is_empty())
  );

  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  assert_eq!(prepared.which_match("Case-1234").unwrap(), vec![0]);
}

#[test]
fn prepared_lazy_regex_artifacts_can_override_global_omit() {
  let mut regex = RegexPattern::new(r"\bClaim-\d{4}\b");
  regex.lazy = true;
  regex.prefilter_any = vec![String::from("Claim-")];
  regex.prepared_artifact_policy = PreparedArtifactPolicy::Include;
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions {
    regex_artifact_policy: RegexArtifactPolicy::Omit,
    ..TextSearchOptions::default()
  };

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_eq!(artifacts.regex_sets.len(), 1);
  assert!(
    artifacts
      .regex_sets
      .first()
      .is_some_and(|artifact| !artifact.bytes.is_empty())
  );

  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  assert_eq!(prepared.which_match("Claim-1234").unwrap(), vec![0]);
}

#[test]
fn prepared_eager_regex_artifacts_can_override_global_omit() {
  let mut regex = RegexPattern::new(r"\bReceipt-\d{4}\b");
  regex.prepared_artifact_policy = PreparedArtifactPolicy::Include;
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions {
    regex_artifact_policy: RegexArtifactPolicy::Omit,
    ..TextSearchOptions::default()
  };

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_eq!(artifacts.regex_sets.len(), 1);
  assert!(
    artifacts
      .regex_sets
      .first()
      .is_some_and(|artifact| !artifact.bytes.is_empty())
  );

  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  assert_eq!(prepared.which_match("Receipt-1234").unwrap(), vec![0]);
}

#[test]
fn prepared_eager_regex_artifacts_can_be_omitted() {
  let mut regex = RegexPattern::new(r"\bOrder-\d{4}\b");
  regex.prepared_artifact_policy = PreparedArtifactPolicy::Omit;
  let patterns = vec![PatternEntry::Regex(regex)];
  let options = TextSearchOptions::default();

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_ne!(
    artifacts.regex_sets,
    Vec::<stella_text_search_core::PreparedRegexArtifact>::new()
  );
  assert!(
    artifacts
      .regex_sets
      .iter()
      .all(|artifact| artifact.bytes.is_empty())
  );

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  assert_eq!(
    prepared.find_iter("Order-1234").unwrap(),
    direct.find_iter("Order-1234").unwrap()
  );
}

#[test]
fn prepared_eager_regex_artifacts_can_be_omitted_by_default() {
  let patterns = vec![
    PatternEntry::Regex(RegexPattern::new(r"\bAlpha-\d{4}\b")),
    PatternEntry::Regex(RegexPattern::new(r"\bBeta-\d{4}\b")),
  ];
  let options = TextSearchOptions {
    regex_artifact_policy: RegexArtifactPolicy::Omit,
    ..TextSearchOptions::default()
  };

  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  assert_ne!(
    artifacts.regex_sets,
    Vec::<stella_text_search_core::PreparedRegexArtifact>::new()
  );
  assert!(
    artifacts
      .regex_sets
      .iter()
      .all(|artifact| artifact.bytes.is_empty())
  );

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  assert_eq!(
    prepared.find_iter("Alpha-1234 Beta-1234").unwrap(),
    direct.find_iter("Alpha-1234 Beta-1234").unwrap()
  );
}

#[test]
fn eager_artifact_policies_bound_runtime_topology() {
  let patterns = (0..32)
    .map(|index| {
      let mut regex = RegexPattern::new(format!(r"TOKEN{index}-\d{{2}}"));
      regex.prepared_artifact_policy = if index % 2 == 0 {
        PreparedArtifactPolicy::Include
      } else {
        PreparedArtifactPolicy::Omit
      };
      PatternEntry::Regex(regex)
    })
    .collect::<Vec<_>>();
  let options = TextSearchOptions {
    regex_chunk_size: Some(32),
    ..TextSearchOptions::default()
  };

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  let prepared =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();
  let haystack = "TOKEN3-42 TOKEN18-77";

  assert_eq!(direct.engine_stats().regex_slots, 1);
  assert_eq!(prepared.engine_stats().regex_slots, 2);
  assert_eq!(artifacts.regex_sets.len(), 2);
  assert_eq!(
    artifacts
      .regex_sets
      .iter()
      .filter(|artifact| artifact.bytes.is_empty())
      .count(),
    1
  );
  assert_eq!(
    prepared.find_iter(haystack).unwrap(),
    direct.find_iter(haystack).unwrap()
  );
}

#[test]
fn mixed_artifact_groups_preserve_equal_span_pattern_priority() {
  let patterns = [
    PreparedArtifactPolicy::Omit,
    PreparedArtifactPolicy::Include,
  ]
  .into_iter()
  .enumerate()
  .map(|(index, policy)| {
    let mut regex = RegexPattern::new(if index == 0 { r"A{2}" } else { r"A+" });
    regex.prepared_artifact_policy = policy;
    PatternEntry::Regex(regex)
  })
  .collect::<Vec<_>>();
  let options = TextSearchOptions::default();
  let reference_options = TextSearchOptions {
    regex_chunk_size: Some(1),
    ..options
  };
  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  let grouped =
    TextSearch::with_prepared_artifacts(patterns.clone(), options, &artifacts)
      .unwrap();
  let reference = TextSearch::new(patterns, reference_options).unwrap();

  assert_eq!(
    grouped.find_iter("AA").unwrap(),
    reference.find_iter("AA").unwrap()
  );
  assert_eq!(
    grouped
      .replace_all("AA", &["first".into(), "second".into()])
      .unwrap(),
    "first"
  );
}

proptest::proptest! {
  #![proptest_config(ProptestConfig::with_cases(64))]

  #[test]
  fn mixed_artifact_grouping_matches_single_pattern_reference(
    tokens in proptest::collection::vec(0_u8..8, 0..128),
    overlap_all in proptest::prop_oneof![Just(false), Just(true)],
  ) {
    let patterns = (0..8)
      .map(|index| {
        let mut regex = RegexPattern::new(format!(r"T{index}\d?"));
        regex.prepared_artifact_policy = if index % 2 == 0 {
          PreparedArtifactPolicy::Include
        } else {
          PreparedArtifactPolicy::Omit
        };
        PatternEntry::Regex(regex)
      })
      .collect::<Vec<_>>();
    let haystack = tokens
      .iter()
      .map(|token| format!("T{}{}", token % 8, token % 10))
      .collect::<Vec<_>>()
      .join(" ");
    let overlap_strategy = if overlap_all {
      OverlapStrategy::All
    } else {
      OverlapStrategy::Longest
    };
    let options = TextSearchOptions {
      overlap_strategy,
      ..TextSearchOptions::default()
    };
    let reference_options = TextSearchOptions {
      overlap_strategy,
      regex_chunk_size: Some(1),
      ..TextSearchOptions::default()
    };
    let artifacts =
      TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
    let grouped = TextSearch::with_prepared_artifacts(
      patterns.clone(),
      options,
      &artifacts,
    ).unwrap();
    let reference = TextSearch::new(patterns, reference_options).unwrap();

    proptest::prop_assert_eq!(
      grouped.find_iter(&haystack).unwrap(),
      reference.find_iter(&haystack).unwrap(),
    );
    proptest::prop_assert_eq!(
      grouped.which_match(&haystack).unwrap(),
      reference.which_match(&haystack).unwrap(),
    );
  }
}

#[test]
fn prepared_all_literal_artifacts_load_without_patterns() {
  let mut patterns = (0..SPLIT_LITERAL_FIXTURE_SIZE)
    .map(|index| PatternEntry::from(format!("term-{index}")))
    .collect::<Vec<_>>();
  *patterns.get_mut(0).unwrap() = PatternEntry::from("alpha");
  *patterns.get_mut(SPLIT_LITERAL_FIXTURE_CHUNK_SIZE).unwrap() =
    PatternEntry::from("alpha beta");
  let options = TextSearchOptions {
    all_literal: true,
    whole_words: true,
    case_insensitive: true,
    overlap_strategy: OverlapStrategy::All,
    ..TextSearchOptions::default()
  };

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let artifacts = TextSearch::prepare_artifacts(patterns, options).unwrap();
  let prepared =
    TextSearch::with_prepared_all_literal_artifacts(options, &artifacts)
      .unwrap();

  assert_eq!(prepared.len(), direct.len());
  assert_eq!(prepared.engine_stats(), direct.engine_stats());
  assert_eq!(
    prepared.find_iter("ALPHA beta").unwrap(),
    direct.find_iter("ALPHA beta").unwrap()
  );
}

#[test]
fn prepared_all_literal_artifacts_preserve_exact_split_threshold() {
  let mut patterns = (0..SPLIT_LITERAL_FIXTURE_CHUNK_SIZE)
    .map(|index| PatternEntry::from(format!("term-{index}")))
    .collect::<Vec<_>>();
  *patterns.get_mut(0).unwrap() = PatternEntry::from("alpha");
  let options = TextSearchOptions {
    all_literal: true,
    whole_words: true,
    unicode_boundaries: true,
    ..TextSearchOptions::default()
  };

  let direct = TextSearch::new(patterns.clone(), options).unwrap();
  let artifacts = TextSearch::prepare_artifacts(patterns, options).unwrap();
  let prepared =
    TextSearch::with_prepared_all_literal_artifacts(options, &artifacts)
      .unwrap();

  assert_eq!(prepared.engine_stats(), direct.engine_stats());
  assert_eq!(
    prepared.find_iter("alpha").unwrap(),
    direct.find_iter("alpha").unwrap()
  );
}

#[test]
fn prepared_all_literal_artifacts_reject_literal_option_mismatch() {
  let patterns = vec![PatternEntry::from("alpha")];
  let prepare_options = TextSearchOptions {
    all_literal: true,
    whole_words: false,
    ..TextSearchOptions::default()
  };
  let artifacts =
    TextSearch::prepare_artifacts(patterns, prepare_options).unwrap();

  let load_options = TextSearchOptions {
    all_literal: true,
    whole_words: true,
    ..TextSearchOptions::default()
  };
  let loaded =
    TextSearch::with_prepared_all_literal_artifacts(load_options, &artifacts);

  assert!(
    matches!(loaded, Err(Error::PreparedAhoOptionsMismatch { .. })),
    "all-literal prepared artifacts should reject literal option drift"
  );
}

#[test]
fn prepared_all_literal_artifacts_reject_non_identity_artifacts() {
  let patterns = vec![
    PatternEntry::Fuzzy(FuzzyPattern::new("alpha", FuzzyDistance::Exact(1))),
    PatternEntry::from("beta"),
  ];
  let options = TextSearchOptions::default();
  let artifacts = TextSearch::prepare_artifacts(patterns, options).unwrap();

  let loaded =
    TextSearch::with_prepared_all_literal_artifacts(options, &artifacts);

  assert!(
    matches!(loaded, Err(Error::PreparedAhoIdentityMismatch { .. })),
    "no-pattern all-literal loading should require identity artifacts"
  );
}

#[test]
fn prepared_artifacts_reject_invalid_bytes() {
  let error =
    PreparedTextSearchArtifacts::from_bytes(b"not-valid").unwrap_err();

  assert!(
    matches!(error, Error::PreparedArtifactInvalid { .. }),
    "invalid artifact bytes should fail at the format boundary"
  );
}

#[test]
fn prepared_artifacts_reject_previous_artifact_version() {
  let mut bytes = Vec::new();
  bytes.extend_from_slice(b"TXSRCH01");
  bytes.extend_from_slice(&4u32.to_le_bytes());
  bytes.extend_from_slice(&0u32.to_le_bytes());

  let error = PreparedTextSearchArtifacts::from_bytes(&bytes).unwrap_err();

  assert!(
    matches!(error, Error::PreparedArtifactInvalid { .. }),
    "previous prepared artifact versions should fail at the format boundary"
  );
}

#[test]
fn prepared_artifacts_reject_impossible_artifact_count() {
  let mut bytes = Vec::new();
  bytes.extend_from_slice(b"TXSRCH01");
  bytes.extend_from_slice(&6u32.to_le_bytes());
  bytes.extend_from_slice(&u32::MAX.to_le_bytes());

  let error = PreparedTextSearchArtifacts::from_bytes(&bytes).unwrap_err();

  assert!(
    matches!(error, Error::PreparedArtifactInvalid { .. }),
    "impossible artifact counts should fail before allocation"
  );
}

#[test]
fn prepared_artifacts_reject_impossible_regex_artifact_count() {
  let mut bytes = Vec::new();
  bytes.extend_from_slice(b"TXSRCH01");
  bytes.extend_from_slice(&6u32.to_le_bytes());
  bytes.extend_from_slice(&0u32.to_le_bytes());
  bytes.extend_from_slice(&u32::MAX.to_le_bytes());

  let error = PreparedTextSearchArtifacts::from_bytes(&bytes).unwrap_err();

  assert!(
    matches!(error, Error::PreparedArtifactInvalid { .. }),
    "impossible regex artifact counts should fail before allocation"
  );
}

#[test]
fn literal_pattern_options_fall_back_to_global_options() {
  let search = TextSearch::new(
    vec![PatternEntry::Literal(LiteralPattern::new("alpha"))],
    TextSearchOptions {
      case_insensitive: true,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  assert!(search.is_match("ALPHA").unwrap());
}

#[test]
fn literal_longest_selection_matches_typescript_api() {
  for patterns in [vec!["a", "aa"], vec!["aa", "a"]] {
    let search = TextSearch::new(
      patterns.into_iter().map(PatternEntry::from),
      TextSearchOptions::default(),
    )
    .unwrap();
    let matches = search.find_iter("aa").unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(
      matches.first().map(|found| (
        found.text.as_str(),
        found.start,
        found.end
      )),
      Some(("aa", 0, 2))
    );
  }
}

#[test]
fn single_literal_engine_matches_global_selection_on_generated_corpus() {
  let literals = (1..=24)
    .map(|length| "a".repeat(length))
    .collect::<Vec<_>>();
  let haystack = (0..40).fold(String::new(), |mut haystack, index| {
    haystack.push_str(&"a".repeat((index * 7) % 31));
    haystack.push('b');
    haystack
  });
  let direct = TextSearch::new(
    literals.iter().cloned().map(PatternEntry::from),
    TextSearchOptions {
      all_literal: true,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();
  let mut mixed_patterns = literals
    .into_iter()
    .map(PatternEntry::from)
    .collect::<Vec<_>>();
  mixed_patterns.push(PatternEntry::Regex(RegexPattern::new("z+")));
  let globally_selected =
    TextSearch::new(mixed_patterns, TextSearchOptions::default()).unwrap();

  assert_eq!(
    direct.find_iter(&haystack).unwrap(),
    globally_selected.find_iter(&haystack).unwrap()
  );
}

#[test]
fn ascii_whole_word_is_match_uses_candidate_selection() {
  let search = TextSearch::new(
    vec![PatternEntry::from("a"), PatternEntry::from("a b")],
    TextSearchOptions {
      all_literal: true,
      whole_words: true,
      unicode_boundaries: false,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  assert_eq!(
    search
      .find_iter("a bc")
      .unwrap()
      .iter()
      .map(|found| found.text.as_str())
      .collect::<Vec<_>>(),
    vec!["a"]
  );
  assert!(search.is_match("a bc").unwrap());
}

#[test]
fn single_literal_engine_reports_only_native_iterator_matches() {
  let search = TextSearch::new(
    (1..=24).map(|length| PatternEntry::from("a".repeat(length))),
    TextSearchOptions {
      all_literal: true,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  let result = search.find_iter_with_stats(&"a".repeat(100)).unwrap();
  assert_eq!(result.stats.len(), 1);
  assert_eq!(
    result.stats.first().map(|stats| stats.match_count),
    Some(result.matches.len())
  );
  assert_eq!(result.matches.len(), 5);
}

#[test]
fn every_literal_entry_form_rejects_an_empty_pattern() {
  let mut named = LiteralPattern::new("");
  named.name = Some(String::from("named"));
  let cases = [
    (
      vec![PatternEntry::from("")],
      TextSearchOptions::default(),
      Error::EmptyPattern {
        index: 0,
        name: None,
      },
    ),
    (
      vec![PatternEntry::Literal(LiteralPattern::new(""))],
      TextSearchOptions::default(),
      Error::EmptyPattern {
        index: 0,
        name: None,
      },
    ),
    (
      vec![PatternEntry::Literal(named)],
      TextSearchOptions::default(),
      Error::EmptyPattern {
        index: 0,
        name: Some(String::from("named")),
      },
    ),
    (
      vec![PatternEntry::from("")],
      TextSearchOptions {
        all_literal: true,
        ..TextSearchOptions::default()
      },
      Error::EmptyPattern {
        index: 0,
        name: None,
      },
    ),
  ];

  for (patterns, options, expected) in cases {
    assert_eq!(TextSearch::new(patterns, options).err().unwrap(), expected);
  }
}

proptest::proptest! {
  #![proptest_config(ProptestConfig::with_cases(64))]

  #[test]
  fn empty_literal_entry_forms_are_always_rejected(
    prefix in proptest::collection::vec("[a-z]{1,8}", 0..8),
    named in proptest::prop_oneof![Just(false), Just(true)],
    all_literal in proptest::prop_oneof![Just(false), Just(true)],
  ) {
    let index = prefix.len();
    let mut patterns = prefix.into_iter().map(PatternEntry::from).collect::<Vec<_>>();
    if named {
      let mut literal = LiteralPattern::new("");
      literal.name = Some(String::from("empty"));
      patterns.push(PatternEntry::Literal(literal));
    } else {
      patterns.push(PatternEntry::from(""));
    }
    let error = TextSearch::new(
      patterns,
      TextSearchOptions { all_literal, ..TextSearchOptions::default() },
    ).err().unwrap();
    proptest::prop_assert_eq!(
      error,
      Error::EmptyPattern {
        index,
        name: named.then(|| String::from("empty")),
      },
    );
  }
}

proptest::proptest! {
  #![proptest_config(ProptestConfig::with_cases(64))]

  #[test]
  fn single_non_literal_routes_match_global_routing(
    characters in proptest::collection::vec(
      proptest::prop_oneof![Just('a'), Just('b'), Just(' ')],
      0..96,
    ),
    fuzzy in proptest::prop_oneof![Just(false), Just(true)],
    named in proptest::prop_oneof![Just(false), Just(true)],
    overlap_all in proptest::prop_oneof![Just(false), Just(true)],
    whole_words in proptest::prop_oneof![Just(false), Just(true)],
    pattern_kind in 0_u8..4,
  ) {
    let haystack = characters.into_iter().collect::<String>();
    let mut pattern = match (fuzzy, pattern_kind) {
      (true, _) => PatternEntry::Fuzzy(FuzzyPattern::new("aaa", FuzzyDistance::Exact(1))),
      (false, 0) => PatternEntry::Regex(RegexPattern::new("a+")),
      (false, 1 | 2) => PatternEntry::Regex(RegexPattern::new("a*")),
      (false, _) => PatternEntry::Regex(RegexPattern::new("(?i)b*")),
    };
    if named {
      if let PatternEntry::Regex(pattern) = &mut pattern {
        pattern.name = Some(String::from("regex"));
      }
      if let PatternEntry::Fuzzy(pattern) = &mut pattern {
        pattern.name = Some(String::from("fuzzy"));
      }
    }
    let options = TextSearchOptions {
      overlap_strategy: if overlap_all {
        OverlapStrategy::All
      } else {
        OverlapStrategy::Longest
      },
      whole_words,
      ..TextSearchOptions::default()
    };
    let direct = TextSearch::new(vec![pattern.clone()], options).unwrap();
    let routed = TextSearch::new(
      vec![pattern.clone(), PatternEntry::Literal(LiteralPattern::new("never"))],
      options,
    ).unwrap();

    let candidates = TextSearch::new(
      vec![pattern, PatternEntry::Literal(LiteralPattern::new("never"))],
      TextSearchOptions { overlap_strategy: OverlapStrategy::All, ..options },
    ).unwrap().find_iter(&haystack).unwrap();
    let expected = if overlap_all { candidates } else { main_merge_and_select(candidates) };

    proptest::prop_assert_eq!(
      &direct.find_iter(&haystack).unwrap(),
      &expected,
    );
    proptest::prop_assert_eq!(
      &routed.find_iter(&haystack).unwrap(),
      &expected,
    );
  }
}

#[test]
fn multiple_regex_routes_preserve_main_zero_width_merge_behavior() {
  let patterns = vec![
    PatternEntry::Regex(RegexPattern::new("a*")),
    PatternEntry::Regex(RegexPattern::new("(?i)b*")),
    PatternEntry::Literal(LiteralPattern::new("never")),
  ];

  for (haystack, expected) in [
    ("", vec![(0, 0, 0), (1, 0, 0)]),
    ("ab", vec![(0, 0, 1), (1, 1, 2), (0, 2, 2)]),
  ] {
    let options = TextSearchOptions {
      regex_chunk_size: Some(1),
      ..TextSearchOptions::default()
    };
    let candidates = TextSearch::new(
      patterns.clone(),
      TextSearchOptions {
        overlap_strategy: OverlapStrategy::All,
        ..options
      },
    )
    .unwrap()
    .find_iter(haystack)
    .unwrap();
    let reference = main_merge_and_select(candidates);
    let actual = TextSearch::new(patterns.clone(), options)
      .unwrap()
      .find_iter(haystack)
      .unwrap();
    assert_eq!(actual, reference);
    assert_eq!(
      actual
        .iter()
        .map(|found| (found.pattern, found.start, found.end))
        .collect::<Vec<_>>(),
      expected,
    );
  }
}

#[test]
fn which_match_keeps_cross_engine_overlaps() {
  let search = TextSearch::new(
    vec![
      PatternEntry::from("ab"),
      PatternEntry::Regex(RegexPattern::new("abc")),
    ],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert_eq!(search.find_iter("abc").unwrap().len(), 1);
  assert_eq!(search.which_match("abc").unwrap(), vec![0, 1]);
}

proptest::proptest! {
  #![proptest_config(ProptestConfig::with_cases(512))]

  #[test]
  fn which_match_reports_every_pattern_that_matches_alone(
    patterns in proptest::collection::vec("[abAB]{1,3}", 1..6),
    haystack in "[abAB ]{0,16}",
    whole_words in proptest::bool::ANY,
    case_insensitive in proptest::bool::ANY,
    all_literal in proptest::bool::ANY,
    with_regex in proptest::bool::ANY,
  ) {
    let options = TextSearchOptions {
      whole_words,
      case_insensitive,
      all_literal,
      ..TextSearchOptions::default()
    };
    let mut entries: Vec<PatternEntry> =
      patterns.iter().map(|value| PatternEntry::from(value.as_str())).collect();
    if with_regex && !all_literal {
      entries.insert(0, PatternEntry::Regex(RegexPattern::new("b+")));
    }
    let mut expected = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
      let alone = TextSearch::new(vec![entry.clone()], options).unwrap();
      if alone.is_match(&haystack).unwrap() {
        expected.push(u32::try_from(index).unwrap());
      }
    }
    let search = TextSearch::new(entries, options).unwrap();
    proptest::prop_assert_eq!(search.which_match(&haystack).unwrap(), expected);
  }
}

#[test]
fn which_match_keeps_all_regex_members_across_chunks() {
  let patterns = vec![
    PatternEntry::Regex(RegexPattern::new("a+")),
    PatternEntry::from("beta"),
    PatternEntry::Regex(RegexPattern::new("a{2}")),
    PatternEntry::Regex(RegexPattern::new("a+")),
    PatternEntry::Regex(RegexPattern::new("z+")),
  ];
  for size in [1, 2, 4] {
    let options = TextSearchOptions {
      regex_chunk_size: Some(size),
      ..TextSearchOptions::default()
    };
    let artifacts =
      TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
    let direct = TextSearch::new(patterns.clone(), options).unwrap();
    let prepared = TextSearch::with_prepared_artifacts(
      patterns.clone(),
      options,
      &artifacts,
    )
    .unwrap();
    for search in [direct, prepared] {
      assert_eq!(search.which_match("aa beta").unwrap(), vec![0, 1, 2, 3]);
    }
  }
}

#[test]
fn regex_chunking_matches_typescript_heuristics() {
  let patterns = (0..100)
    .map(|index| PatternEntry::from(format!(r"field{index}\s*:\s*\d+")))
    .collect::<Vec<_>>();
  let search = TextSearch::new(patterns, TextSearchOptions::default()).unwrap();

  let stats = search.engine_stats();
  assert!(stats.regex_slots > 1);
  assert!(stats.regex_slots < 100);
}

#[test]
fn explicit_regex_chunk_size_is_respected() {
  let patterns = (0..100)
    .map(|index| PatternEntry::from(format!(r"field{index}\s*:\s*\d+")))
    .collect::<Vec<_>>();
  let search = TextSearch::new(
    patterns,
    TextSearchOptions {
      regex_chunk_size: Some(32),
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  assert_eq!(search.engine_stats().regex_slots, 4);
}

#[test]
fn complex_regexes_are_isolated() {
  let patterns = (0..10)
    .map(|index| {
      PatternEntry::from(format!(
        r"(?<![\p{{L}}\p{{N}}])entity{index}[\p{{L}}\p{{N}}]{{1,20}}(?![\p{{L}}\p{{N}}])"
      ))
    })
    .collect::<Vec<_>>();
  let search = TextSearch::new(patterns, TextSearchOptions::default()).unwrap();

  assert_eq!(search.engine_stats().regex_slots, 10);
}

#[test]
fn lazy_regex_prefilter_skips_regex_build_when_prefilter_misses() {
  let mut regex = RegexPattern::new("(");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("needle"));

  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert!(!search.is_match("haystack").unwrap());
  assert!(search.is_match("needle").is_err());
}

#[test]
fn is_match_short_circuits_multi_engine_overlap_all_searches() {
  let mut regex = RegexPattern::new("(");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("needle"));

  let search = TextSearch::new(
    vec![PatternEntry::from("needle"), PatternEntry::Regex(regex)],
    TextSearchOptions {
      overlap_strategy: OverlapStrategy::All,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  assert!(search.is_match("needle").unwrap());
  assert!(search.find_iter("needle").is_err());
}

#[test]
fn warm_lazy_regex_initializes_without_prefilter_hit() {
  let mut regex = RegexPattern::new("(");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("needle"));

  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert!(search.warm_lazy_regex().is_err());
}

#[test]
fn warm_lazy_regex_initializes_prepared_lazy_slots() {
  let mut patterns = Vec::new();
  for index in 0..8 {
    let mut regex = RegexPattern::new(format!("token{index}\\s+\\d+"));
    regex.lazy = true;
    patterns.push(PatternEntry::Regex(regex));
  }
  let options = TextSearchOptions::default();
  let artifacts =
    TextSearch::prepare_artifacts(patterns.clone(), options).unwrap();
  let search =
    TextSearch::with_prepared_artifacts(patterns, options, &artifacts).unwrap();

  assert_eq!(search.engine_stats().regex_slots, 8);
  search.warm_lazy_regex().unwrap();

  let matches = search.find_iter("before token6 42 after").unwrap();

  assert_eq!(matches.len(), 1);
  assert_eq!(matches.first().map(|match_| match_.pattern), Some(6));
}

#[test]
fn non_lazy_prefilter_does_not_gate_sibling_patterns_in_shared_slot() {
  // A non-lazy regex carrying `prefilter_any` shares a chunked slot with other
  // regexes. The prefilter must not be promoted to a slot-wide gate, otherwise
  // a haystack that only matches a sibling pattern would be skipped. This
  // mirrors the TS layer, which applies explicit prefilters to lazy patterns
  // only.
  let mut prefiltered = RegexPattern::new("foo");
  prefiltered.prefilter_any.push(String::from("needle"));

  let search = TextSearch::new(
    vec![
      PatternEntry::Regex(prefiltered),
      PatternEntry::Regex(RegexPattern::new("bar")),
    ],
    TextSearchOptions::default(),
  )
  .unwrap();

  // "bar" contains neither "foo" nor the "needle" prefilter literal, yet the
  // second pattern must still match.
  let matches = search.find_iter("bar").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| found.pattern)
      .collect::<Vec<_>>(),
    vec![1]
  );
}

#[test]
fn all_literal_identity_sets_split_and_select_globally() {
  let mut patterns = (0..SPLIT_LITERAL_FIXTURE_SIZE)
    .map(|index| PatternEntry::from(format!("term-{index}")))
    .collect::<Vec<_>>();
  *patterns.get_mut(0).unwrap() = PatternEntry::from("alpha");
  *patterns.get_mut(SPLIT_LITERAL_FIXTURE_CHUNK_SIZE).unwrap() =
    PatternEntry::from("alpha beta");

  let search = TextSearch::new(
    patterns,
    TextSearchOptions {
      all_literal: true,
      whole_words: true,
      case_insensitive: true,
      overlap_strategy: OverlapStrategy::All,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  let stats = search.engine_stats();
  assert_eq!(stats.split_literal_slots, 1);
  assert_eq!(stats.split_literal_engines, 2);
  let matches = search.find_iter("ALPHA beta").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![
      (0, "ALPHA"),
      (SPLIT_LITERAL_FIXTURE_CHUNK_PATTERN, "ALPHA beta")
    ]
  );
}

#[test]
fn long_split_literal_search_preserves_global_overlap_order() {
  let mut patterns = (0..SPLIT_LITERAL_FIXTURE_SIZE)
    .map(|index| PatternEntry::from(format!("term-{index}")))
    .collect::<Vec<_>>();
  *patterns.get_mut(0).unwrap() = PatternEntry::from("alpha");
  *patterns.get_mut(SPLIT_LITERAL_FIXTURE_CHUNK_SIZE).unwrap() =
    PatternEntry::from("alpha beta");

  let search = TextSearch::new(
    patterns,
    TextSearchOptions {
      all_literal: true,
      whole_words: true,
      case_insensitive: true,
      overlap_strategy: OverlapStrategy::All,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();
  assert_eq!(search.engine_stats().split_literal_engines, 2);

  let haystack = format!("{} ALPHA beta", "x ".repeat(17_000));
  let matches = search.find_iter(&haystack).unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![
      (0, "ALPHA"),
      (SPLIT_LITERAL_FIXTURE_CHUNK_PATTERN, "ALPHA beta")
    ]
  );
}

#[test]
fn find_stats_report_regex_slots_and_split_literal_subslots() {
  let regex_search = TextSearch::new(
    (0..6).map(|index| {
      let mut pattern = RegexPattern::new(format!(r"TOKEN{index}-\d+"));
      pattern.lazy = true;
      PatternEntry::Regex(pattern)
    }),
    TextSearchOptions::default(),
  )
  .unwrap();
  let regex_result = regex_search
    .find_iter_with_stats(&format!("{} TOKEN3-42", "x".repeat(33_000)))
    .unwrap();

  assert_eq!(
    regex_result
      .matches
      .iter()
      .map(|found| (found.pattern, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![(3, "TOKEN3-42")]
  );
  assert_eq!(
    regex_result
      .stats
      .iter()
      .filter(|stat| stat.engine == EngineKind::Regex)
      .map(|stat| stat.pattern_count)
      .sum::<usize>(),
    6
  );
  assert!(
    regex_result
      .stats
      .windows(2)
      .all(|pair| pair.first().map(|stat| stat.slot)
        <= pair.get(1).map(|stat| stat.slot))
  );

  let mut literal_patterns = (0..SPLIT_LITERAL_FIXTURE_SIZE)
    .map(|index| PatternEntry::from(format!("term-{index}")))
    .collect::<Vec<_>>();
  *literal_patterns.get_mut(0).unwrap() = PatternEntry::from("alpha");
  *literal_patterns
    .get_mut(SPLIT_LITERAL_FIXTURE_CHUNK_SIZE)
    .unwrap() = PatternEntry::from("alpha beta");
  let literal_search = TextSearch::new(
    literal_patterns,
    TextSearchOptions {
      all_literal: true,
      whole_words: true,
      case_insensitive: true,
      overlap_strategy: OverlapStrategy::All,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();
  let literal_result = literal_search
    .find_iter_with_stats(&format!("{} ALPHA beta", "x ".repeat(17_000)))
    .unwrap();

  assert_eq!(
    literal_result
      .matches
      .iter()
      .map(|found| (found.pattern, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![
      (0, "ALPHA"),
      (SPLIT_LITERAL_FIXTURE_CHUNK_PATTERN, "ALPHA beta")
    ]
  );
  assert_eq!(
    literal_result
      .stats
      .iter()
      .filter(|stat| stat.engine == EngineKind::SplitLiteral)
      .map(|stat| stat.pattern_count)
      .sum::<usize>(),
    SPLIT_LITERAL_FIXTURE_SIZE
  );
  assert!(
    literal_result
      .stats
      .iter()
      .any(|stat| stat.subslot == Some(1))
  );
}

#[test]
fn literal_overlap_all_returns_same_start_matches() {
  let search = TextSearch::new(
    [
      PatternEntry::from("Alice"),
      PatternEntry::from("Alice Smith"),
    ],
    TextSearchOptions {
      whole_words: true,
      overlap_strategy: OverlapStrategy::All,
      all_literal: true,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  let matches = search.find_iter("Alice Smith signed").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.start, found.end, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![(0, 0, 5, "Alice"), (1, 0, 11, "Alice Smith")]
  );
}

#[test]
fn explicit_literal_overlap_all_returns_same_start_matches() {
  let search = TextSearch::new(
    [
      PatternEntry::Literal(LiteralPattern {
        pattern: String::from("Alice"),
        name: None,
        case_insensitive: None,
        whole_words: Some(true),
      }),
      PatternEntry::Literal(LiteralPattern {
        pattern: String::from("Alice Smith"),
        name: None,
        case_insensitive: None,
        whole_words: Some(true),
      }),
    ],
    TextSearchOptions {
      overlap_strategy: OverlapStrategy::All,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  let matches = search.find_iter("Alice Smith signed").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.start, found.end, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![(0, 0, 5, "Alice"), (1, 0, 11, "Alice Smith")]
  );
}

#[test]
fn regex_overlap_all_returns_same_start_matches() {
  let search = TextSearch::new(
    [
      PatternEntry::Regex(RegexPattern::new("Alice")),
      PatternEntry::Regex(RegexPattern::new("Alice Smith")),
    ],
    TextSearchOptions {
      overlap_strategy: OverlapStrategy::All,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  let matches = search.find_iter("Alice Smith signed").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.start, found.end, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![(0, 0, 5, "Alice"), (1, 0, 11, "Alice Smith")]
  );
}

#[test]
fn regex_overlap_all_does_not_infer_single_pattern_prefilters() {
  let search = TextSearch::new(
    [
      PatternEntry::Regex(RegexPattern::new("Alice.*|Bob")),
      PatternEntry::Regex(RegexPattern::new("Carol")),
    ],
    TextSearchOptions {
      overlap_strategy: OverlapStrategy::All,
      ..TextSearchOptions::default()
    },
  )
  .unwrap();

  let matches = search.find_iter("Bob and Carol").unwrap();
  assert_eq!(
    matches
      .iter()
      .map(|found| (found.pattern, found.start, found.end, found.text.as_str()))
      .collect::<Vec<_>>(),
    vec![(0, 0, 3, "Bob"), (1, 8, 13, "Carol")]
  );
}

#[test]
fn count_alternations_ignores_escaped_and_class_pipes() {
  assert_eq!(count_alternations("a|b|c"), 3);
  assert_eq!(count_alternations(r"a\|b"), 1);
  assert_eq!(count_alternations("[a|b]"), 1);
  assert_eq!(count_alternations("(a|(b|c))|d"), 2);
}

#[test]
fn classify_patterns_preserves_metadata() {
  let mut regex = RegexPattern::new("x|y");
  regex.name = Some(String::from("test"));
  let classified =
    classify_patterns(&[PatternEntry::Regex(regex)], false).unwrap();

  let pattern = classified.first().unwrap();
  assert_eq!(pattern.alternation_count, 2);
  assert_eq!(pattern.original_index, 0);
  assert_eq!(pattern.name.as_deref(), Some("test"));
  assert!(!pattern.is_literal);
}

#[test]
fn inferred_prefixes_preserve_unicode_branches_and_offsets() {
  for (pattern, word) in [
    (r"AB\d+|\bČaj\b", "Čaj"),
    ("AB[0-9]+|東京", "東京"),
    ("AB(?:C|D)+|β", "β"),
    ("AB😀?C", "ABC"),
    ("AB😀*C", "ABC"),
    ("AB😀{0,2}C", "ABC"),
  ] {
    let search = TextSearch::new(
      vec![PatternEntry::from(pattern)],
      TextSearchOptions::default(),
    )
    .unwrap();
    let prefix = "😀 e\u{301} ";
    let text = format!("{prefix}{word}!");
    assert!(search.is_match(&text).unwrap());
    let bytes = search.find_iter(&text).unwrap();
    let units = search.find_iter_utf16(&text).unwrap();
    assert_eq!(bytes.len(), 1);
    assert_eq!(units.len(), 1);
    let found = bytes.first().unwrap();
    let utf16 = units.first().unwrap();
    assert_eq!(found.text, word);
    assert_eq!(utf16.text, word);
    let through_word = format!("{prefix}{word}");
    assert_eq!(usize::try_from(found.start).unwrap(), prefix.len());
    assert_eq!(usize::try_from(found.end).unwrap(), through_word.len());
    assert_eq!(
      usize::try_from(utf16.start).unwrap(),
      prefix.encode_utf16().count()
    );
    assert_eq!(
      usize::try_from(utf16.end).unwrap(),
      through_word.encode_utf16().count()
    );
    assert_eq!(
      search.replace_all(&text, &[String::from("#")]).unwrap(),
      format!("{prefix}#!")
    );
  }
}

#[test]
fn case_insensitive_prefilter_uses_engine_case_folding() {
  // The inferred leading-literal prefilter for `(?i)search` must fold like the
  // regex engine. U+017F (long s) folds to `s` under Unicode simple case
  // folding, so the engine matches `ſearch`. A `to_lowercase`-based prefilter
  // would leave the long s unchanged and wrongly skip the regex, a false
  // negative. Routing case-insensitive prefilters through Aho-Corasick keeps
  // the gate consistent with the engine.
  let search = TextSearch::new(
    vec![PatternEntry::from("(?i)search")],
    TextSearchOptions::default(),
  )
  .unwrap();

  let matches = search.find_iter("\u{017F}earch").unwrap();
  assert_eq!(matches.len(), 1);
  assert_eq!(matches.first().map(|found| found.start), Some(0));
}

#[test]
fn lazy_regex_prefilter_regex_gates_engine_build() {
  // `prefilter_regex` is a secondary gate: the regex engine is only evaluated
  // when the prefilter regex also matches. The pattern `(` is invalid, so a
  // gate miss must short-circuit without building the engine, and a gate hit
  // must surface the build error. Mirrors the TS `prefilterRegex.test` gate.
  let mut regex = RegexPattern::new("(");
  regex.lazy = true;
  regex.prefilter_regex = Some(String::from(r"\d{3}"));

  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert!(!search.is_match("no digits here").unwrap());
  assert!(search.is_match("year 123").is_err());
}

#[test]
fn inline_prefilter_matches_ascii_needles_in_unicode_haystacks() {
  let mut regex = RegexPattern::new("(");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("token"));
  regex.prefilter_case_insensitive = Some(true);
  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert!(search.is_match("případ TOKEN").is_err());
}

#[test]
fn inline_prefilter_matches_unicode_case_folds() {
  let mut regex = RegexPattern::new("(");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("straße"));
  regex.prefilter_case_insensitive = Some(true);
  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert!(search.is_match("STRASSE").is_err());
}

#[test]
fn lazy_regex_prefilter_window_matches_unbounded_results() {
  let haystack = format!(
    "{} alpha token 42 {} beta token 77 {}",
    "noise ".repeat(4_000),
    "noise ".repeat(2_000),
    "noise ".repeat(1_000)
  );

  let mut bounded =
    RegexPattern::new(r"(?<!\w)(?:alpha|beta)\s+token\s+\d{2}(?!\w)");
  bounded.lazy = true;
  bounded.prefilter_any.push(String::from("token"));
  bounded.prefilter_window_bytes = Some(32);

  let mut unbounded = bounded.clone();
  unbounded.prefilter_window_bytes = None;

  let bounded_search = TextSearch::new(
    vec![PatternEntry::Regex(bounded)],
    TextSearchOptions::default(),
  )
  .unwrap();
  let unbounded_search = TextSearch::new(
    vec![PatternEntry::Regex(unbounded)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert_eq!(
    bounded_search.find_iter(&haystack).unwrap(),
    unbounded_search.find_iter(&haystack).unwrap()
  );
}

#[test]
fn lazy_regex_prefilter_window_keeps_contextual_matches_near_cue() {
  let haystack = format!(
    "2024-01-01 {} Invoice date 2026-06-29 paid",
    "noise ".repeat(20)
  );
  let mut regex = RegexPattern::new(r"\b\d{4}-\d{2}-\d{2}\b");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("Invoice"));
  regex.prefilter_window_bytes = Some(32);

  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();
  let matches = search.find_iter(&haystack).unwrap();

  assert_eq!(
    matches
      .iter()
      .map(|found| found.text.as_str())
      .collect::<Vec<_>>(),
    vec!["2026-06-29"]
  );
}

#[test]
fn lazy_regex_prefilter_window_keeps_exact_internal_edge_matches() {
  let mut regex = RegexPattern::new("foo");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("foo"));
  regex.prefilter_window_bytes = Some(0);

  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();
  let matches = search.find_iter("xfoo").unwrap();

  assert_eq!(
    matches
      .iter()
      .map(|found| found.text.as_str())
      .collect::<Vec<_>>(),
    vec!["foo"]
  );
}

#[test]
fn lazy_regex_prefilter_window_verifies_internal_edge_matches() {
  let mut regex = RegexPattern::new(r"(?<!\w)foo");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("foo"));
  regex.prefilter_window_bytes = Some(0);

  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert_eq!(
    search.find_iter("xfoo").unwrap(),
    Vec::<stella_text_search_core::Match>::new()
  );
  assert!(!search.is_match("xfoo").unwrap());
}

#[test]
fn lazy_regex_prefilter_window_keeps_lookbehind_context() {
  let mut bounded = RegexPattern::new(r"(?<=x)foo");
  bounded.lazy = true;
  bounded.prefilter_any.push(String::from("foo"));
  bounded.prefilter_window_bytes = Some(0);

  let mut unbounded = bounded.clone();
  unbounded.prefilter_window_bytes = None;

  let bounded_search = TextSearch::new(
    vec![PatternEntry::Regex(bounded)],
    TextSearchOptions::default(),
  )
  .unwrap();
  let unbounded_search = TextSearch::new(
    vec![PatternEntry::Regex(unbounded)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert_eq!(
    bounded_search.find_iter("xfoo").unwrap(),
    unbounded_search.find_iter("xfoo").unwrap()
  );
  assert!(bounded_search.is_match("xfoo").unwrap());
}

#[test]
fn lazy_regex_prefilter_window_uses_overlapping_cue_hits() {
  let mut bounded = RegexPattern::new("a");
  bounded.lazy = true;
  bounded.prefilter_any.push(String::from("aa"));
  bounded.prefilter_window_bytes = Some(0);

  let mut unbounded = bounded.clone();
  unbounded.prefilter_window_bytes = None;

  let bounded_search = TextSearch::new(
    vec![PatternEntry::Regex(bounded)],
    TextSearchOptions::default(),
  )
  .unwrap();
  let unbounded_search = TextSearch::new(
    vec![PatternEntry::Regex(unbounded)],
    TextSearchOptions::default(),
  )
  .unwrap();

  assert_eq!(
    bounded_search.find_iter("aaa").unwrap(),
    unbounded_search.find_iter("aaa").unwrap()
  );
}

proptest::proptest! {
  #![proptest_config(ProptestConfig::with_cases(48))]

  #[test]
  fn nested_cues_preserve_the_entire_window(
    parts in proptest::collection::vec(
      proptest::prop_oneof![Just("#αβΩβδ"), Just("#αβ"), Just("#α"), Just("🦊")],
      1..48,
    ),
    reverse in proptest::bool::ANY,
  ) {
    let haystack = parts.join(" ");
    let mut cues = vec![String::from("β"), String::from("αβΩβδ")];
    if reverse {
      cues.reverse();
    }
    // The long cue bridges two disjoint β hits and extends both edges.
    let starts = haystack.match_indices("#αβΩβδ")
      .map(|(start, _)| u32::try_from(start.saturating_add(1)).unwrap())
      .collect::<Vec<_>>();
    for pattern in ["αβΩβδ", "(?<=#)α"] {
      let mut regex = RegexPattern::new(pattern);
      regex.lazy = true;
      regex.prefilter_any.clone_from(&cues);
      regex.prefilter_window_bytes = Some(0);
      let search = TextSearch::new(
        vec![PatternEntry::Regex(regex)],
        TextSearchOptions::default(),
      ).unwrap();
      let matches = search.find_iter(&haystack).unwrap();
      let actual = matches.iter().map(|found| found.start).collect::<Vec<_>>();
      proptest::prop_assert_eq!(&actual, &starts);
      proptest::prop_assert_eq!(search.is_match(&haystack).unwrap(), !starts.is_empty());
    }
  }

  #[test]
  fn windowed_lazy_regex_matches_unbounded_for_generated_contexts(
    prefix in "[a-z ]{0,64}",
    middle in "[a-z ]{0,64}",
    suffix in "[a-z ]{0,64}",
    first in 0u16..1000,
    second in 0u16..1000,
  ) {
    let haystack = format!(
      "{prefix} alpha token {first} {middle} beta token {second} {suffix}"
    );

    let mut bounded =
      RegexPattern::new(r"(?<!\w)(?:alpha|beta)\s+token\s+\d{1,3}(?!\w)");
    bounded.lazy = true;
    bounded.prefilter_any.push(String::from("token"));
    bounded.prefilter_window_bytes = Some(32);

    let mut unbounded = bounded.clone();
    unbounded.prefilter_window_bytes = None;

    let bounded_search = TextSearch::new(
      vec![PatternEntry::Regex(bounded)],
      TextSearchOptions::default(),
    )
    .unwrap();
    let unbounded_search = TextSearch::new(
      vec![PatternEntry::Regex(unbounded)],
      TextSearchOptions::default(),
    )
    .unwrap();

    proptest::prop_assert_eq!(
      bounded_search.find_iter(&haystack).unwrap(),
      unbounded_search.find_iter(&haystack).unwrap()
    );
  }
}

#[test]
fn lazy_regex_prefilter_any_and_regex_are_combined() {
  // When both prefilters are present they form an AND gate: the engine runs
  // only if the literal prefilter and the regex prefilter both match.
  let mut regex = RegexPattern::new("(");
  regex.lazy = true;
  regex.prefilter_any.push(String::from("token"));
  regex.prefilter_regex = Some(String::from(r"\d{3}"));

  let search = TextSearch::new(
    vec![PatternEntry::Regex(regex)],
    TextSearchOptions::default(),
  )
  .unwrap();

  // Literal present but regex misses: gated out, no build.
  assert!(!search.is_match("token only").unwrap());
  // Regex matches but literal missing: gated out, no build.
  assert!(!search.is_match("123 only").unwrap());
  // Both present: gate opens and the invalid engine build surfaces.
  assert!(search.is_match("token 123").is_err());
}
