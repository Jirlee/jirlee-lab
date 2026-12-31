//! Distributes lines among pages and writes the file.

use std::io::Write as _;

use flate2::{Compression, write::ZlibEncoder};
use pdf_writer::{Content, Filter, Finish as _, Name, Pdf, Rect, Ref, Str, TextStr};

use super::letters::Letters;
use super::typesetting::{Line, Typesetter};
use crate::Language;

/// A4. All lengths are in points, 72 to the inch.
const PAGE: (f32, f32) = (595.28, 841.89);
const MARGIN: f32 = 70.0;
/// The size of the text, and of the numbers at the foot of the pages.
const TEXT: f32 = 12.5;
const NUMBER: f32 = 9.0;
/// From one line to the next. Kurdish needs room for its marks.
const LEADING: f32 = 22.5;
const AFTER_PARAGRAPH: f32 = 8.0;
/// Above and below the thin line between two texts.
const AROUND_RULE: f32 = 16.0;
const FONT: Name = Name(b"F");

/// The PDF file with these texts.
pub fn write(title: &str, language: Language, texts: &[&str]) -> Vec<u8> {
    let mut writer = Writer { typesetter: Typesetter::new(), letters: Letters::default(), pages: vec![Content::new()], y: PAGE.1 - MARGIN };
    for (i, text) in texts.iter().enumerate() {
        if i > 0 {
            writer.rule();
        }
        text.lines().for_each(|paragraph| writer.paragraph(paragraph));
    }
    writer.number_pages(language);
    writer.finish(title, language)
}

struct Writer {
    typesetter: Typesetter,
    letters: Letters,
    pages: Vec<Content>,
    /// How far up the last page is still empty.
    y: f32,
}

impl Writer {
    fn paragraph(&mut self, text: &str) {
        for line in self.typesetter.lines(text, (PAGE.0 - 2.0 * MARGIN) * 1000.0 / TEXT) {
            if self.y - LEADING < MARGIN {
                self.pages.push(Content::new());
                self.y = PAGE.1 - MARGIN;
            }
            self.y -= LEADING;
            let x = if line.right_to_left { PAGE.0 - MARGIN - line.width * TEXT / 1000.0 } else { MARGIN };
            let page = self.pages.len() - 1;
            self.show(page, &line, TEXT, (x, self.y));
        }
        self.y -= AFTER_PARAGRAPH;
    }

    /// Between two texts, but not at the top of a page.
    fn rule(&mut self) {
        self.y -= AROUND_RULE;
        if let Some(page) = self.pages.last_mut().filter(|_| self.y > MARGIN + LEADING + AROUND_RULE) {
            page.set_stroke_gray(0.8).set_line_width(0.5).move_to(MARGIN, self.y).line_to(PAGE.0 - MARGIN, self.y).stroke();
        }
        self.y -= AROUND_RULE - AFTER_PARAGRAPH;
    }

    fn number_pages(&mut self, language: Language) {
        if self.pages.len() == 1 {
            return;
        }
        for page in 0..self.pages.len() {
            for line in self.typesetter.lines(&language.number(page + 1), PAGE.0) {
                self.pages[page].set_fill_gray(0.45);
                self.show(page, &line, NUMBER, ((PAGE.0 - line.width * NUMBER / 1000.0) / 2.0, MARGIN / 2.0));
            }
        }
    }

    /// Writes a line that begins at this place.
    fn show(&mut self, page: usize, line: &Line, size: f32, (left, base): (f32, f32)) {
        let page = &mut self.pages[page];
        page.begin_text().set_font(FONT, size);
        for row in line.glyphs.chunk_by(|a, b| a.y == b.y) {
            page.set_text_matrix([1.0, 0.0, 0.0, 1.0, left + row[0].x * size / 1000.0, base + row[0].y * size / 1000.0]);
            let mut row_shown = page.show_positioned();
            let mut items = row_shown.items();
            let mut waiting: Vec<u8> = Vec::new();
            // where a letter comes to stand by itself
            let mut next = row[0].x;
            for glyph in row {
                if (glyph.x - next).abs() > 0.5 {
                    items.show(Str(&waiting)).adjust(next - glyph.x);
                    waiting.clear();
                }
                let (number, width) = self.letters.number(glyph);
                waiting.extend(number.to_be_bytes());
                next = glyph.x + width;
            }
            items.show(Str(&waiting));
        }
        page.end_text();
    }

    fn finish(self, title: &str, language: Language) -> Vec<u8> {
        let mut pdf = Pdf::new();
        let mut last = 0;
        let mut address = || {
            last += 1;
            Ref::new(last)
        };
        let [catalog, tree, info, font] = std::array::from_fn(|_| address());

        let mut root = pdf.catalog(catalog);
        root.pages(tree).lang(TextStr(language.code()));
        root.viewer_preferences().display_doc_title(true);
        root.finish();
        pdf.document_info(info).title(TextStr(title)).creator(TextStr("Jirlee Lab"));

        let pages: Vec<(Ref, Ref, Content)> = self.pages.into_iter().map(|content| (address(), address(), content)).collect();
        pdf.pages(tree).kids(pages.iter().map(|page| page.0)).count(pages.len() as i32);
        for (page, body, content) in pages {
            let mut page = pdf.page(page);
            page.parent(tree).media_box(Rect::new(0.0, 0.0, PAGE.0, PAGE.1)).contents(body);
            page.resources().fonts().pair(FONT, font);
            page.finish();
            pdf.stream(body, &packed(&content.finish())).filter(Filter::FlateDecode);
        }
        self.letters.write(&mut pdf, font, address);
        pdf.finish()
    }
}

/// Bytes in the way that [`Filter::FlateDecode`] reads.
pub fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::best());
    zlib.write_all(bytes).and_then(|()| zlib.finish()).expect("the memory takes everything")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_goes_on_on_the_next_page() {
        let text = "Silav li hemûyan, ev nivîsek dirêj e. ".repeat(300);
        let pages = |texts: &[&str]| String::from_utf8_lossy(&write("a", Language::Kurmanji, texts)).matches("/MediaBox").count();
        assert_eq!(pages(&["Silav"]), 1);
        assert_eq!(pages(&[]), 1, "a file without a page cannot be opened");
        assert!(pages(&[&text]) > 3);
    }

    #[test]
    fn a_file_holds_only_the_letters_it_uses() {
        assert!(write("a", Language::Sorani, &["سڵاو لە هەمووان، چۆنن؟"]).len() < 12_000);
    }
}
