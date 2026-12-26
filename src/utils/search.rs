//! Code mostly produced by Claude Opus 5.5
//! In-memory search for UI lists: filters, ranks and highlights rows as the
//! user types. It only depends on `std`, so the file can be copied anywhere.
//!
//! Describe each row with an [`Entry`], hand the entries to a [`Search`], and
//! draw the rows its [`hits`](Search::hits) point at:
//!
//! ```ignore
//! // Once, and again whenever the rows change
//! let search = Search::new(rows.iter().map(|row| {
//!     Entry::new(&row.name).details(row.keys.iter().map(ToString::to_string))
//! }));
//!
//! // update
//! Message::Search(query) => self.search.set_query(query),
//!
//! // view
//! text_input("Search", self.search.query()).on_input(Message::Search);
//!
//! for hit in self.search.hits() {
//!     let row = &self.rows[hit.index()];
//!
//!     rich_text(
//!         segments(&row.name, hit.ranges(0))
//!             .into_iter()
//!             .map(|(text, matched)| span(text).color_maybe(matched.then_some(accent))),
//!     )
//! }
//! ```
//!
//! # Matching
//! - Every word typed must be found in the row, in any order and any field.
//! - Case, common accents and punctuation are ignored, so `scifi`, `sci fi`
//!   and `sci-fi` all find "Sci-Fi", and `amelie` finds "Amélie".
//! - A match may start inside a word, but may only run on into the next word
//!   if it started at the beginning of one. `playto` finds "Play Toggle" and
//!   `yt` does not.
//! - `+` ties words into a shortcut. All its parts must begin words of the
//!   same field, in any order, so `ctrl+f` finds "Ctrl + f" but not a row with
//!   "Ctrl" in one field and an "f" in another.
//! - A query with nothing but symbols, such as `/`, is matched literally.
//!
//! An empty query returns every row in its original order. Otherwise better
//! matches come first, and equal ones keep their original order.

use std::ops::Range;

/// The searchable text of one row.
///
/// The name is field `0`, and each detail takes the next number, in the order
/// added. [`Hit::ranges`] uses the same numbers.
#[derive(Debug, Clone)]
pub struct Entry {
    fields: Vec<Vec<Glyph>>,
}

impl Entry {
    /// Creates an [`Entry`] with the given name.
    pub fn new(name: impl AsRef<str>) -> Self {
        Self {
            fields: vec![fold(name.as_ref())],
        }
    }

    /// Adds secondary text: a description, a shortcut or an alias. Partial
    /// matches here count for half as much as those in the name.
    pub fn detail(mut self, detail: impl AsRef<str>) -> Self {
        self.fields.push(fold(detail.as_ref()));
        self
    }

    /// Adds several details, each as its own field.
    pub fn details(self, details: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        details.into_iter().fold(self, Entry::detail)
    }
}

/// A row that matches the current query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    index: usize,
    score: u32,
    ranges: Vec<Vec<Range<usize>>>,
}

impl Hit {
    /// The position of the row in the entries given to the [`Search`].
    pub fn index(&self) -> usize {
        self.index
    }

    /// The matched byte ranges of a field, sorted and without overlaps. Pass
    /// them to [`segments`] along with the field's original text.
    pub fn ranges(&self, field: usize) -> &[Range<usize>] {
        self.ranges.get(field).map_or(&[], Vec::as_slice)
    }
}

/// A query, and the entries it matches.
#[derive(Debug, Clone, Default)]
pub struct Search {
    query: String,
    entries: Vec<Entry>,
    hits: Vec<Hit>,
}

impl Search {
    /// Creates a [`Search`] with an empty query, which matches every entry.
    pub fn new(entries: impl IntoIterator<Item = Entry>) -> Self {
        let mut search = Self::default();
        search.set_entries(entries);
        search
    }

    pub fn insert_entry(&mut self, entry: Entry) {
        self.entries.push(entry);
        self.refresh();
    }

    /// Replaces the entries, keeping the query. Call this when the rows change,
    /// since every [`Hit`] refers to its row by position.
    pub fn set_entries(&mut self, entries: impl IntoIterator<Item = Entry>) {
        self.entries = entries.into_iter().collect();
        self.refresh();
    }

    /// Replaces the query.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.refresh();
    }

    /// The query, exactly as typed.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The matching rows, best first.
    pub fn hits(&self) -> &[Hit] {
        &self.hits
    }

    fn refresh(&mut self) {
        let query = Query::parse(&self.query);

        self.hits = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| query.matches(index, entry))
            .collect();

        // The sort is stable, so equal scores keep the original order
        self.hits.sort_by_key(|hit| std::cmp::Reverse(hit.score));
    }
}

/// Splits `text` into consecutive pieces, each paired with whether it lies in
/// one of the `ranges`. Joining the pieces always gives back `text`.
pub fn segments<'a>(text: &'a str, ranges: &[Range<usize>]) -> Vec<(&'a str, bool)> {
    let mut segments = Vec::with_capacity(ranges.len() * 2 + 1);
    let mut end = 0;

    for range in ranges {
        // Ranges made for some other text may not fit this one
        let (Some(before), Some(matched)) = (text.get(end..range.start), text.get(range.clone()))
        else {
            break;
        };

        segments.push((before, false));
        segments.push((matched, true));
        end = range.end;
    }

    segments.push((&text[end..], false));
    segments.retain(|(piece, _)| !piece.is_empty());
    segments
}

// How well a word matches a field
const INSIDE: u32 = 1;
const WORD_START: u32 = 2;
const WHOLE_WORD: u32 = 3;
const FIELD_START: u32 = 4;
const FIRST_WORD: u32 = 5;
/// The whole field. High enough that an exact detail, such as an alias, beats
/// any partial match in a name.
const EXACT: u32 = 12;

/// A folded character, and where it came from.
#[derive(Debug, Clone)]
struct Glyph {
    char: char,
    /// The bytes of the original text it stands for.
    source: Range<usize>,
    /// Whether it begins a word.
    start: bool,
    /// Whether it is a space or punctuation.
    symbol: bool,
}

#[derive(Debug, Default)]
struct Query {
    /// Each term is one word, or the several parts of a shortcut.
    terms: Vec<Vec<Vec<char>>>,
    /// The whole query as one word, if it has more than one. Rewards rows with
    /// the words next to each other and in order.
    phrase: Option<Vec<char>>,
}

impl Query {
    fn parse(query: &str) -> Self {
        let glyphs = fold(query);

        if glyphs.iter().all(|glyph| glyph.symbol) {
            let literal: Vec<char> = glyphs
                .iter()
                .map(|glyph| glyph.char)
                .filter(|char| !char.is_whitespace())
                .collect();

            return Self {
                terms: (!literal.is_empty())
                    .then(|| vec![literal])
                    .into_iter()
                    .collect(),
                phrase: None,
            };
        }

        let mut terms: Vec<Vec<Vec<char>>> = Vec::new();
        let mut tied = false;

        for word in glyphs.split(|glyph| glyph.char.is_whitespace()) {
            for (i, part) in word.split(|glyph| glyph.char == '+').enumerate() {
                tied |= i > 0;

                let mut chars = letters(part);

                if chars.is_empty() {
                    // A lone symbol means something in `ctrl + /`, but not in
                    // `cats & dogs`
                    if !tied || part.is_empty() {
                        continue;
                    }

                    chars = part.iter().map(|glyph| glyph.char).collect();
                }

                match terms.last_mut() {
                    Some(term) if tied => term.push(chars),
                    _ => terms.push(vec![chars]),
                }

                tied = false;
            }
        }

        let words = terms.iter().map(Vec::len).sum::<usize>();
        let phrase = (words > 1).then(|| terms.iter().flatten().flatten().copied().collect());

        Self { terms, phrase }
    }

    fn matches(&self, index: usize, entry: &Entry) -> Option<Hit> {
        let mut score = 0;
        let mut ranges = vec![Vec::new(); entry.fields.len()];

        for term in &self.terms {
            let mut best = None;

            for (i, field) in entry.fields.iter().enumerate() {
                if let Some((quality, found)) = find_term(field, term) {
                    ranges[i].extend(found);
                    best = best.max(Some(weigh(i, quality)));
                }
            }

            score += best?;
        }

        if let Some(phrase) = &self.phrase {
            score += entry
                .fields
                .iter()
                .enumerate()
                .filter_map(|(i, field)| Some(weigh(i, find(field, phrase)?.0)))
                .max()
                .unwrap_or_default();
        }

        ranges.iter_mut().for_each(merge);

        Some(Hit {
            index,
            score,
            ranges,
        })
    }
}

fn weigh(field: usize, quality: u32) -> u32 {
    if field == 0 { quality * 2 } else { quality }
}

/// Finds every part of a term in a field. A shortcut is as good as its worst
/// part.
fn find_term(field: &[Glyph], term: &[Vec<char>]) -> Option<(u32, Vec<Range<usize>>)> {
    let mut worst = EXACT;
    let mut ranges = Vec::with_capacity(term.len());

    for part in term {
        let (quality, range) = find(field, part)?;

        if term.len() > 1 && quality < WORD_START {
            return None;
        }

        worst = worst.min(quality);
        ranges.push(range);
    }

    Some((worst, ranges))
}

/// Finds the best match of a word in a field, or the first of equals.
fn find(field: &[Glyph], word: &[char]) -> Option<(u32, Range<usize>)> {
    let mut best: Option<(u32, Range<usize>)> = None;

    for start in 0..field.len() {
        let Some(end) = match_at(field, start, word) else {
            continue;
        };

        let quality = quality(field, start, end);

        if best.as_ref().is_none_or(|(best, _)| quality > *best) {
            best = Some((
                quality,
                field[start].source.start..field[end - 1].source.end,
            ));
        }
    }

    best
}

/// Matches a word from exactly `start`, skipping any symbols in between, and
/// returns where the match ends.
fn match_at(field: &[Glyph], start: usize, word: &[char]) -> Option<usize> {
    let mut at = start;

    for (i, char) in word.iter().enumerate() {
        if i > 0 {
            while field.get(at)?.symbol && field[at].char != *char {
                at += 1;
            }
        }

        let glyph = field.get(at)?;
        let runs_on = i > 0 && glyph.start && !field[start].start;

        if glyph.char != *char || runs_on {
            return None;
        }

        at += 1;
    }

    Some(at)
}

fn quality(field: &[Glyph], start: usize, end: usize) -> u32 {
    let first = field[..start].iter().all(|glyph| glyph.symbol);
    let last = field[end..].iter().all(|glyph| glyph.symbol);
    let whole = field
        .get(end)
        .is_none_or(|glyph| glyph.start || glyph.symbol);

    match (first, field[start].start, whole) {
        (true, _, _) if last => EXACT,
        (true, _, true) => FIRST_WORD,
        (true, _, false) => FIELD_START,
        (_, true, true) => WHOLE_WORD,
        (_, true, false) => WORD_START,
        _ => INSIDE,
    }
}

fn letters(glyphs: &[Glyph]) -> Vec<char> {
    glyphs
        .iter()
        .filter(|glyph| !glyph.symbol)
        .map(|glyph| glyph.char)
        .collect()
}

/// Sorts the ranges and joins those that touch.
fn merge(ranges: &mut Vec<Range<usize>>) {
    ranges.sort_by_key(|range| range.start);
    ranges.dedup_by(|next, previous| {
        let touching = next.start <= previous.end;

        if touching {
            previous.end = previous.end.max(next.end);
        }

        touching
    });
}

/// Lowercases text and strips its accents, remembering where each character
/// came from and where words begin. The capital in "ArrowLeft" begins a word.
fn fold(text: &str) -> Vec<Glyph> {
    let mut glyphs: Vec<Glyph> = Vec::with_capacity(text.len());
    let mut previous: Option<char> = None;

    for (at, original) in text.char_indices() {
        let source = at..at + original.len_utf8();

        // An accent stored as its own character belongs to the letter before
        if is_accent(original) {
            if let Some(glyph) = glyphs.last_mut() {
                glyph.source.end = source.end;
            }

            continue;
        }

        let symbol = !original.is_alphanumeric();
        let start = symbol
            || previous.is_none_or(|previous| {
                !previous.is_alphanumeric() || (previous.is_lowercase() && original.is_uppercase())
            });

        let folded = original
            .to_lowercase()
            .filter(|char| !is_accent(*char))
            .flat_map(|char| {
                let (first, second) = unaccent(char);
                std::iter::once(first).chain(second)
            });

        for (i, char) in folded.enumerate() {
            glyphs.push(Glyph {
                char,
                source: source.clone(),
                start: start && i == 0,
                symbol,
            });
        }

        previous = Some(original);
    }

    glyphs
}

fn is_accent(char: char) -> bool {
    matches!(char, '\u{300}'..='\u{36f}')
}

/// Replaces a lowercase letter with its plain form, which may be two letters.
/// `std` has no Unicode decomposition, so this covers the accented letters of
/// Latin, Greek and Cyrillic by table, and leaves everything else as is.
fn unaccent(char: char) -> (char, Option<char>) {
    const PLAIN: &[(char, &str)] = &[
        ('a', "àáâãäåāăąǎǟǡǻȁȃȧḁạảấầẩẫậắằẳẵặ"),
        ('b', "ḃḅḇ"),
        ('c', "çćĉċčḉ"),
        ('d', "ďđðḋḍḏḑḓ"),
        ('e', "èéêëēĕėęěȅȇȩḕḗḙḛḝẹẻẽếềểễệ"),
        ('f', "ḟ"),
        ('g', "ĝğġģǧǵḡ"),
        ('h', "ĥħȟḣḥḧḩḫẖ"),
        ('i', "ìíîïĩīĭįıǐȉȋḭḯỉị"),
        ('j', "ĵǰ"),
        ('k', "ķǩḱḳḵ"),
        ('l', "ĺļľłḷḹḻḽ"),
        ('m', "ḿṁṃ"),
        ('n', "ñńņňǹṅṇṉṋ"),
        ('o', "òóôõöøōŏőơǒǫǭǿȍȏȫȭȯȱṍṏṑṓọỏốồổỗộớờởỡợ"),
        ('p', "ṕṗ"),
        ('r', "ŕŗřȑȓṙṛṝṟ"),
        ('s', "śŝşšșṡṣṥṧṩ"),
        ('t', "ţťțṫṭṯṱẗ"),
        ('u', "ùúûüũūŭůűųưǔǖǘǚǜȕȗṳṵṷṹṻụủứừửữự"),
        ('v', "ṽṿ"),
        ('w', "ŵẁẃẅẇẉẘ"),
        ('x', "ẋẍ"),
        ('y', "ýÿŷȳẏẙỳỵỷỹ"),
        ('z', "źżžẑẓẕ"),
        ('α', "ά"),
        ('ε', "έ"),
        ('η', "ή"),
        ('ι', "ίϊΐ"),
        ('ο', "ό"),
        ('σ', "ς"),
        ('υ', "ύϋΰ"),
        ('ω', "ώ"),
        ('г', "ѓ"),
        ('е', "ёѐ"),
        ('и', "йѝ"),
        ('і', "ї"),
        ('к', "ќ"),
        ('у', "ў"),
    ];

    match char {
        _ if char.is_ascii() => (char, None),
        'æ' | 'ǽ' | 'ǣ' => ('a', Some('e')),
        'œ' => ('o', Some('e')),
        'ß' => ('s', Some('s')),
        'þ' => ('t', Some('h')),
        _ => PLAIN
            .iter()
            .find(|(_, accented)| accented.contains(char))
            .map_or((char, None), |(plain, _)| (*plain, None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names that match, best first.
    fn find<'a>(names: &[&'a str], query: &str) -> Vec<&'a str> {
        let mut search = Search::new(names.iter().map(Entry::new));
        search.set_query(query);
        search.hits().iter().map(|hit| names[hit.index()]).collect()
    }

    /// The text with its matches in brackets, or `None` without a match.
    fn mark(text: &str, query: &str) -> Option<String> {
        let mut search = Search::new([Entry::new(text)]);
        search.set_query(query);

        let segments = segments(text, search.hits().first()?.ranges(0));
        let joined: String = segments.iter().map(|(piece, _)| *piece).collect();
        assert_eq!(joined, text);

        Some(
            segments
                .into_iter()
                .map(|(piece, matched)| match matched {
                    true => format!("[{piece}]"),
                    false => piece.to_owned(),
                })
                .collect(),
        )
    }

    #[test]
    fn empty_queries_keep_everything_in_order() {
        for query in ["", "   "] {
            assert_eq!(find(&["b", "a", ""], query), ["b", "a", ""]);
        }
    }

    #[test]
    fn better_matches_come_first() {
        let names = [
            "Replay",
            "Media Player",
            "Auto Play",
            "Playlist",
            "Play Next",
            "Play",
        ];
        let best = [
            "Play",
            "Play Next",
            "Playlist",
            "Auto Play",
            "Media Player",
            "Replay",
        ];

        assert_eq!(find(&names, "play"), best);
        assert_eq!(
            find(&["Seek Back Shift", "Back Seek", "Seek Back"], "seek back"),
            ["Seek Back", "Seek Back Shift", "Back Seek"]
        );
    }

    #[test]
    fn every_word_must_match() {
        assert_eq!(
            find(&["Play Next", "Play Toggle"], "tog play"),
            ["Play Toggle"]
        );
        assert!(find(&["Play Next"], "play zzz").is_empty());
    }

    #[test]
    fn punctuation_is_optional() {
        for query in ["sci-fi", "scifi", "sci fi", "SCI—FI"] {
            assert_eq!(find(&["Drama", "Sci-Fi"], query), ["Sci-Fi"], "{query}");
        }

        assert_eq!(mark("Sci-Fi", "scifi").unwrap(), "[Sci-Fi]");
        assert_eq!(mark("Ender's Game", "enders").unwrap(), "[Ender's] Game");
        assert_eq!(
            mark("Cats and Dogs", "cats & dogs").unwrap(),
            "[Cats] and [Dogs]"
        );
    }

    #[test]
    fn matches_only_run_on_from_a_word_start() {
        assert_eq!(mark("Play Toggle", "playto").unwrap(), "[Play To]ggle");
        assert_eq!(mark("Play Toggle", "yt"), None);
        assert_eq!(mark("ArrowLeft", "left").unwrap(), "Arrow[Left]");
    }

    #[test]
    fn other_scripts() {
        let names = ["Любимые", "お気に入り", "즐겨찾기"];
        assert_eq!(find(&names, "люб"), ["Любимые"]);
        assert_eq!(find(&names, "入り"), ["お気に入り"]);
        assert_eq!(find(&names, "즐겨"), ["즐겨찾기"]);
        assert!(find(&names, "зима").is_empty());
    }

    #[test]
    fn highlights_whole_characters() {
        assert_eq!(mark("Amélie", "AMEL").unwrap(), "[Amél]ie");
        assert_eq!(mark("Ame\u{301}lie", "amé").unwrap(), "[Ame\u{301}]lie");
        assert_eq!(mark("Straße", "stras").unwrap(), "[Straß]e");
        assert_eq!(mark("İstanbul", "ist").unwrap(), "[İst]anbul");
        assert_eq!(mark("ΟΔΟΣ", "οδος").unwrap(), "[ΟΔΟΣ]");
        assert_eq!(
            mark("Play Player", "play playe").unwrap(),
            "[Play] [Playe]r"
        );
    }

    #[test]
    fn shortcuts() {
        let names = [
            "Forward Ctrl",
            "Shift + Ctrl + f",
            "Ctrl + F5",
            "Ctrl + s",
            "Ctrl + f",
        ];

        for query in ["ctrl+f", "Ctrl + F"] {
            assert_eq!(find(&names, query)[0], "Ctrl + f", "{query}");
            assert!(!find(&names, query).contains(&"Ctrl + s"), "{query}");
        }

        assert_eq!(find(&names, "ctrl+shift+f"), ["Shift + Ctrl + f"]);
        assert_eq!(find(&names, "ctrl+").len(), names.len());
        assert_eq!(find(&["Ctrl + /", "Ctrl + s"], "ctrl + /"), ["Ctrl + /"]);
        assert_eq!(find(&["s", "/"], "/"), ["/"]);
    }

    #[test]
    fn shortcut_parts_share_a_field() {
        let mut search = Search::new([
            Entry::new("Settings Open").detail("Ctrl + s").detail("f"),
            Entry::new("Search Toggle").detail("/").detail("Ctrl + f"),
        ]);
        search.set_query("ctrl+f");

        assert_eq!(search.hits().len(), 1);
        assert_eq!(search.hits()[0].index(), 1);
        assert!(search.hits()[0].ranges(1).is_empty());
        assert_eq!(search.hits()[0].ranges(2), [0..4, 7..8]);
    }

    #[test]
    fn details() {
        let mut search = Search::new([
            Entry::new("Audio").detail("subtitle sync"),
            Entry::new("Subtitles").detail("captions"),
            Entry::new("Subsection"),
            Entry::new("Text").details(["cc", "subs"]),
        ]);

        let order = |search: &Search| search.hits().iter().map(Hit::index).collect::<Vec<_>>();

        search.set_query("subs");
        assert_eq!(order(&search), [3, 2]);

        search.set_query("subt");
        assert_eq!(order(&search), [1, 0]);
    }

    #[test]
    fn new_entries_keep_the_query() {
        let mut search = Search::new([Entry::new("Play")]);
        search.set_query("back");
        assert!(search.hits().is_empty());

        search.set_entries([Entry::new("Exit"), Entry::new("Back")]);
        assert_eq!(search.query(), "back");
        assert_eq!(search.hits()[0].index(), 1);
    }

    #[test]
    fn segments_survive_the_wrong_text() {
        assert_eq!(segments("é", &[0..1, 1..2]), [("é", false)]);
        assert_eq!(segments("ab", &[0..1, 5..9]), [("a", true), ("b", false)]);
    }
}
