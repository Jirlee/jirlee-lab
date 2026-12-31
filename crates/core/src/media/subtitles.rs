//! Shares the words of a transcript out among subtitles.
//!
//! Every sentence starts a new subtitle. One that is too long for a single subtitle is given as many as
//! it needs and shared among them fairly, so that no lonely word is left for the last. Among the places
//! near the fair one, a cut prefers a comma and avoids words that lean on the next one ("لە", "li", "the").

use tinyasr::Word;

/// How much a subtitle shows at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// One line, as in films.
    Line,
    /// One short line, for vertical video.
    ShortLine,
    /// One word.
    Word,
}

/// Text that is shown for some time.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    /// When it appears, in milliseconds.
    pub start: u32,
    /// When it disappears, in milliseconds.
    pub end: u32,
    /// A single line.
    pub text: String,
}

/// The most that a subtitle may hold.
#[derive(Clone, Copy)]
struct Room {
    letters: usize,
    time: u32,
}

/// 42 letters and seven seconds are the usual limits for films.
const LINE: Room = Room { letters: 42, time: 7000 };
/// Fits a telephone that is held upright, in large letters.
const SHORT_LINE: Room = Room { letters: 18, time: 3500 };
/// Without a full stop, silence of this length ends a sentence too.
const SILENCE: u32 = 1000;
/// Nobody can read what is gone sooner.
const SHORTEST: u32 = 800;
/// A calm reader needs this long for a letter.
const PER_LETTER: u32 = 60;

/// The subtitles of a transcript, in order. They never overlap.
pub fn cues(words: &[Word], style: Style) -> Vec<Cue> {
    let units = units(words);
    let mut cues: Vec<Cue> = match style {
        Style::Word => units.iter().map(|unit| cue(std::slice::from_ref(unit))).collect(),
        Style::Line => units.chunk_by(|a, b| !a.ends_before(b)).flat_map(|sentence| share(sentence, LINE)).collect(),
        Style::ShortLine => units.chunk_by(|a, b| !a.ends_before(b)).flat_map(|sentence| share(sentence, SHORT_LINE)).collect(),
    };
    linger(&mut cues);
    cues
}

/// A word with the punctuation that belongs to it. It is never torn apart.
struct Unit {
    text: String,
    start: u32,
    end: u32,
    opens_line: bool,
}

fn units(words: &[Word]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::with_capacity(words.len());
    for word in words {
        let (text, end) = (word.text.trim(), milliseconds(word.end));
        match units.last_mut() {
            Some(before) if word.join => {
                before.text.push_str(text);
                before.end = end;
            }
            _ if text.is_empty() => {}
            _ => units.push(Unit { text: text.into(), start: milliseconds(word.start), end, opens_line: word.text.starts_with('\n') }),
        }
    }
    units
}

fn milliseconds(seconds: f32) -> u32 {
    (seconds * 1000.0).round() as u32
}

impl Unit {
    /// Whether the sentence is over after this word.
    fn ends_before(&self, next: &Unit) -> bool {
        let bare = self.text.trim_end_matches(['"', '\'', ')', ']', '»', '”', '’']);
        next.opens_line || next.start.saturating_sub(self.end) >= SILENCE || bare.ends_with(['.', '!', '?', '…', '؟', '۔'])
    }

    /// How many letters further from the fair place a cut may be to avoid this word, or nearer to find it.
    fn unwillingness(&self) -> i32 {
        if self.text.ends_with([',', ';', ':', '،', '؛']) {
            -8
        } else if LEANING.contains(&self.text.to_lowercase().as_str()) {
            12
        } else {
            0
        }
    }
}

/// Words that mean nothing without the one that follows.
#[rustfmt::skip]
const LEANING: [&str; 58] = [
    "لە", "بە", "بۆ", "و", "یان", "کە", "تا", "هەتا", "بێ", "وەک", "ئەم", "ئەو", "هەر", "نێو", "ناو", "سەر", "ژێر",
    "li", "di", "ji", "bi", "bo", "û", "an", "yan", "ku", "heta", "bê", "wek", "ev", "ew", "her", "ya", "yê", "yên", "nav", "ser", "bin",
    "a", "the", "of", "in", "on", "at", "to", "for", "from", "with", "by", "and", "or", "but", "that", "is", "are", "my", "your", "his",
];

/// Shares a sentence out among as many subtitles as it needs.
fn share(mut rest: &[Unit], room: Room) -> Vec<Cue> {
    let mut cues = Vec::new();
    while !rest.is_empty() {
        let (now, later) = rest.split_at(first_share(rest, room));
        cues.push(cue(now));
        rest = later;
    }
    cues
}

/// How many of these words go into the next subtitle, if all that are needed should hold about the same.
fn first_share(rest: &[Unit], room: Room) -> usize {
    let time = rest.last().map_or(0, |last| last.end.saturating_sub(rest[0].start));
    let needed = letters(rest).div_ceil(room.letters).max(time.div_ceil(room.time) as usize);
    if needed <= 1 {
        return rest.len();
    }
    let fair = (letters(rest) / needed) as i32;
    let cost = |&count: &usize| (letters(&rest[..count]) as i32 - fair).abs() + rest[count - 1].unwillingness();
    // a single word that is longer than a line still needs its subtitle
    (1..rest.len()).take_while(|&count| count == 1 || letters(&rest[..count]) <= room.letters).min_by_key(cost).unwrap_or(rest.len())
}

/// The length of these words as a line.
fn letters(units: &[Unit]) -> usize {
    units.iter().map(|unit| unit.text.chars().count() + 1).sum::<usize>().saturating_sub(1)
}

fn cue(units: &[Unit]) -> Cue {
    let text = units.iter().map(|unit| unit.text.as_str()).collect::<Vec<_>>().join(" ");
    Cue { start: units.first().map_or(0, |unit| unit.start), end: units.last().map_or(0, |unit| unit.end), text }
}

/// Leaves every subtitle on the screen until it can have been read, or the next one comes.
fn linger(cues: &mut [Cue]) {
    let mut next = u32::MAX;
    for cue in cues.iter_mut().rev() {
        let reading = SHORTEST.max(PER_LETTER * cue.text.chars().count() as u32);
        cue.end = cue.end.max(cue.start + reading).min(next).max(cue.start + 1);
        next = cue.start;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recognition::join;

    fn word(text: &str, start: f32, join: bool) -> Word {
        Word { text: text.into(), start, end: start + 0.3, join }
    }

    fn said(sentence: &str) -> Vec<Word> {
        sentence.split(' ').enumerate().map(|(i, t)| word(t, i as f32 * 0.4, false)).collect()
    }

    fn lines(words: &[Word], style: Style) -> Vec<String> {
        cues(words, style).into_iter().map(|c| c.text).collect()
    }

    #[test]
    fn long_sentences_are_shared_evenly_and_never_overlap() {
        let words = said(
            "On Friday we walked from the old market to the citadel and drank tea with a baker who has lived in the same street since the winter of 1974.",
        );
        for style in [Style::Line, Style::ShortLine, Style::Word] {
            let cues = cues(&words, style);
            assert!(cues.windows(2).all(|p| p[0].end <= p[1].start && p[0].start < p[0].end));
            assert_eq!(cues.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" "), join(&words), "no word lost or moved");
            match style {
                Style::Line => assert!(cues.iter().all(|c| (12..=42).contains(&c.text.chars().count()))),
                Style::ShortLine => assert!(cues.iter().all(|c| c.text.chars().count() <= 18)),
                Style::Word => assert_eq!(cues.len(), words.len()),
            }
        }
    }

    #[test]
    fn a_sorani_line_does_not_end_with_a_preposition() {
        let words = said("ئەم ڕاپۆرتە باس لە بارودۆخی ئابووری دەکات لە شارەکانی هەرێمی کوردستان و هەروەها لە گوندەکانی دەوروبەری هەولێر");
        let lines = lines(&words, Style::Line);
        assert!(lines.len() >= 3);
        for line in &lines[..lines.len() - 1] {
            assert!(!line.ends_with(" لە") && !line.ends_with(" و"), "{line}");
        }
    }

    #[test]
    fn punctuation_stays_on_its_word() {
        let mut words = said("ئەمە تاقیکردنەوەیە");
        words.push(word(".", 0.8, true));
        assert_eq!(lines(&words, Style::Word), ["ئەمە", "تاقیکردنەوەیە."]);
    }

    #[test]
    fn a_new_line_starts_a_new_cue() {
        let words = [word("Silav", 0.0, false), word("\nEz", 0.4, false), word("hatim.", 0.8, false)];
        assert_eq!(lines(&words, Style::Line), ["Silav", "Ez hatim."]);
    }

    #[test]
    fn sentences_end_with_the_marks_of_either_script() {
        for two in ["Tu çawa yî? Ez baş im", "سڵاو چۆنی؟ من باشم", "He said \"no.\" Then left"] {
            assert_eq!(cues(&said(two), Style::Line).len(), 2, "{two}");
        }
    }

    #[test]
    fn a_line_ends_at_a_comma_rather_than_after_it() {
        let words = said("Heke hûn bixwazin em ê sibê werin, lê divê hûn berî nîvro ji me re bibêjin");
        assert_eq!(lines(&words, Style::Line)[0], "Heke hûn bixwazin em ê sibê werin,");
    }

    #[test]
    fn a_short_word_stays_until_it_can_be_read() {
        let mut words = said("Erê. Baş");
        words[1].start = 3.0;
        words[1].end = 3.1;
        let times: Vec<_> = cues(&words, Style::Line).iter().map(|c| (c.start, c.end)).collect();
        assert_eq!(times, [(0, 800), (3000, 3800)]);
    }
}
