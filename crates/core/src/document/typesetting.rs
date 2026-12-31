//! Turns paragraphs into lines, and lines into the letters of the font.

use std::collections::BTreeMap;
use std::ops::Range;

use harfrust::{Direction, FontRef, ShapeOptions, ShaperData, UnicodeBuffer};
use unicode_bidi::{BidiInfo, Level};

use crate::text::reads_right_to_left;

/// Knows both Kurdish alphabets, and is the font of the interface too.
pub const FONT: &[u8] = include_bytes!("../../assets/fonts/Vazirmatn.ttf");

/// A letter, a part of one, or several joined ones, in its place. All lengths are in thousandths of the size of
/// the text.
#[derive(Debug)]
pub struct Glyph {
    /// Its number in the font.
    pub id: u16,
    /// What it stands for. Empty for a mark whose letter says it.
    pub text: String,
    /// From the left end of the line.
    pub x: f32,
    /// Above the line.
    pub y: f32,
    pub width: f32,
}

/// Part of a paragraph that fits between the margins.
#[derive(Debug)]
pub struct Line {
    /// From left to right, whatever the language.
    pub glyphs: Vec<Glyph>,
    pub width: f32,
    pub right_to_left: bool,
}

/// Sets text in [`FONT`].
pub struct Typesetter {
    font: FontRef<'static>,
    data: ShaperData,
    /// The glyph of a space.
    blank: u16,
}

impl Typesetter {
    pub fn new() -> Typesetter {
        let font = FontRef::new(FONT).expect("the font is part of the program");
        let mut typesetter = Typesetter { data: ShaperData::new(&font), font, blank: 0 };
        typesetter.blank = typesetter.glyphs(" ", false).first().map_or(0, |space| space.id);
        typesetter
    }

    /// Breaks a paragraph into lines of at most this width.
    pub fn lines(&self, paragraph: &str, width: f32) -> Vec<Line> {
        // tabs and the like have no letter, and some of them would end the paragraph
        let text: String = paragraph.chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect();
        let right_to_left = reads_right_to_left(&text);
        let level = if right_to_left { Level::rtl() } else { Level::ltr() };
        let order = BidiInfo::new(&text, Some(level));
        let Some(whole) = order.paragraphs.first() else { return Vec::new() };
        let line = |place: Range<usize>| {
            let (levels, runs) = order.visual_runs(whole, place);
            let mut line = Line { glyphs: Vec::new(), width: 0.0, right_to_left };
            for run in runs {
                let right_to_left = levels[run.start].is_rtl();
                let start = line.width;
                for mut glyph in self.glyphs(&text[run], right_to_left) {
                    glyph.x += start;
                    line.width += glyph.width;
                    line.glyphs.push(glyph);
                }
            }
            line
        };
        self.breaks(&text, width).into_iter().map(line).collect()
    }

    /// Where the lines of a text begin and end.
    fn breaks(&self, text: &str, width: f32) -> Vec<Range<usize>> {
        let space = self.width(" ");
        let mut lines = Vec::new();
        let (mut line, mut used) = (0..0, 0.0);
        for word in text.split_whitespace() {
            // words are slices of the text
            let start = word.as_ptr().addr() - text.as_ptr().addr();
            let mut word = start..start + word.len();
            let mut needed = self.width(&text[word.clone()]);
            if !line.is_empty() && used + space + needed <= width {
                line.end = word.end;
                used += space + needed;
                continue;
            }
            if !line.is_empty() {
                lines.push(line);
            }
            // a web address may be longer than a line
            while needed > width {
                let cut = word.start + self.fitting(&text[word.clone()], width);
                lines.push(word.start..cut);
                word.start = cut;
                needed = self.width(&text[word.clone()]);
            }
            (line, used) = (word, needed);
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }

    /// How many bytes of a word fit into this width, at least one letter.
    fn fitting(&self, word: &str, width: f32) -> usize {
        let mut ends = word.char_indices().map(|(at, c)| at + c.len_utf8());
        let first = ends.next().unwrap_or(word.len());
        ends.take_while(|end| self.width(&word[..*end]) <= width).last().unwrap_or(first)
    }

    fn width(&self, text: &str) -> f32 {
        self.glyphs(text, reads_right_to_left(text)).iter().map(|glyph| glyph.width).sum()
    }

    /// The glyphs of a text that runs in one direction, from left to right.
    fn glyphs(&self, text: &str, right_to_left: bool) -> Vec<Glyph> {
        let shaper = self.data.shaper(&self.font).build();
        let thousandths = 1000.0 / shaper.units_per_em() as f32;
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        buffer.set_direction(if right_to_left { Direction::RightToLeft } else { Direction::LeftToRight });
        let shaped = shaper.shape(buffer, ShapeOptions::new());
        let (infos, positions) = (shaped.glyph_infos(), shaped.glyph_positions());

        // several glyphs may stand for the same letters: the widest of them carries the text
        let mut carriers: BTreeMap<usize, usize> = BTreeMap::new();
        for (i, info) in infos.iter().enumerate() {
            let carrier = carriers.entry(info.cluster as usize).or_insert(i);
            if positions[i].x_advance > positions[*carrier].x_advance {
                *carrier = i;
            }
        }
        let meaning = |i: usize| {
            let start = infos[i].cluster as usize;
            let end = carriers.range(start + 1..).next().map_or(text.len(), |(next, _)| *next);
            if carriers[&start] == i { text[start..end].to_owned() } else { String::new() }
        };

        let mut glyphs = Vec::with_capacity(infos.len());
        let mut pen = 0.0;
        for (i, position) in positions.iter().enumerate() {
            let advance = position.x_advance as f32 * thousandths;
            let glyph = Glyph {
                id: infos[i].glyph_id as u16,
                text: meaning(i),
                x: pen + position.x_offset as f32 * thousandths,
                y: position.y_offset as f32 * thousandths,
                width: advance,
            };
            if right_to_left {
                glyphs.extend(self.one_by_one(glyph));
            } else {
                glyphs.push(glyph);
            }
            pen += advance;
        }
        glyphs
    }

    /// Gives every letter that a glyph stands for a place of its own, the last one on the left. Programs that copy
    /// text out of a file turn what they find around, and would write the letters of ڵا in the wrong order.
    fn one_by_one(&self, glyph: Glyph) -> Vec<Glyph> {
        let letters: Vec<char> = glyph.text.chars().rev().map(as_seen).collect();
        let width = glyph.width / letters.len().max(1) as f32;
        let mut glyphs = vec![Glyph { text: letters.iter().take(1).collect(), width, ..glyph }];
        glyphs.extend(letters.iter().zip(1u16..).skip(1).map(|(letter, i)| {
            // the first one is the whole shape; the others only take their share of its width
            Glyph { id: self.blank, text: (*letter).into(), x: glyph.x + width * f32::from(i - 1), y: glyph.y, width }
        }));
        glyphs
    }
}

/// The bracket that is seen where a text from right to left has this one.
fn as_seen(letter: char) -> char {
    const PAIRS: [[char; 2]; 5] = [['(', ')'], ['[', ']'], ['{', '}'], ['«', '»'], ['‹', '›']];
    let other = |[open, close]: [char; 2]| match letter {
        _ if letter == open => Some(close),
        _ if letter == close => Some(open),
        _ => None,
    };
    PAIRS.into_iter().find_map(other).unwrap_or(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: f32 = 36_000.0;

    fn said(line: &Line) -> String {
        line.glyphs.iter().map(|glyph| glyph.text.as_str()).collect()
    }

    #[test]
    fn sorani_letters_are_joined_and_run_from_right_to_left() {
        let line = &Typesetter::new().lines("سڵاو", PAGE)[0];
        assert!(line.right_to_left);
        assert_eq!(said(line), "واڵس", "seen from the left, the last letter comes first");
        let alone = &Typesetter::new().lines("س", PAGE)[0];
        assert!(line.glyphs.iter().all(|glyph| glyph.id != alone.glyphs[0].id), "س has another shape at the beginning of a word");
    }

    #[test]
    fn every_letter_of_kurdish_is_in_the_font() {
        let sorani = "ئابپتجچحخدرڕزژسشعغفڤقکگلڵمنوۆهەیێ ٠١٢٣٤٥٦٧٨٩ ؟،؛«»";
        let kurmanji = "abcçdeêfghiîjklmnopqrsştuûvwxyz ABCÇDEÊFGHIÎJKLMNOPQRSŞTUÛVWXYZ 0123456789 ?!,;“”";
        for text in [sorani, kurmanji] {
            let lines = Typesetter::new().lines(text, 1e6);
            assert!(lines[0].glyphs.iter().all(|glyph| glyph.id != 0), "{text}");
        }
    }

    #[test]
    fn an_english_name_keeps_its_direction_in_a_sorani_line() {
        let line = &Typesetter::new().lines("لە GitHub بوو.", PAGE)[0];
        assert!(line.right_to_left);
        assert_eq!(said(line), ".ووب GitHub ەل");
        let line = &Typesetter::new().lines("(سڵاو)", PAGE)[0];
        assert_eq!(said(line), "(واڵس)", "brackets as they are seen");
    }

    #[test]
    fn lines_fill_the_width_and_lose_no_word() {
        let text = "ئەم ڕاپۆرتە باس لە بارودۆخی ئابووری دەکات لە شارەکانی هەرێمی کوردستان و گوندەکانی دەوروبەری هەولێر";
        let lines = Typesetter::new().lines(text, 12_000.0);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|line| line.width <= 12_000.0));
        let letters: usize = lines.iter().map(|line| said(line).chars().count()).sum();
        assert_eq!(letters, text.chars().count() - (lines.len() - 1), "only the spaces between the lines are gone");
    }

    #[test]
    fn a_word_that_is_longer_than_a_line_is_cut() {
        let address = "https://pad.jirlee.com/".repeat(20);
        let lines = Typesetter::new().lines(&format!("Binêre {address} û"), 20_000.0);
        assert!(lines.iter().all(|line| line.width <= 20_100.0));
        assert_eq!(lines.iter().map(said).collect::<String>().replace(' ', ""), format!("Binêre{address}û"));
    }

    #[test]
    fn empty_and_strange_text_does_no_harm() {
        let typesetter = Typesetter::new();
        assert!(typesetter.lines("", PAGE).is_empty());
        assert!(typesetter.lines(" \t\u{2029}", PAGE).is_empty());
        assert_eq!(typesetter.lines("a\u{2029}b\tc", PAGE).len(), 1);
        let narrow = typesetter.lines("سڵاو 👋🏽 \u{200f}\u{202b}x", 1.0);
        assert!(narrow.len() > 6, "a letter at a time where nothing fits");
    }
}
