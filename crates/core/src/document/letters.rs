//! The letters that a document uses, and only those, as a font inside the file.

use std::collections::HashMap;

use pdf_writer::types::{CidFontType, FontFlags, SystemInfo, UnicodeCmap};
use pdf_writer::{Filter, Finish as _, Name, Pdf, Rect, Ref, Str};
use subsetter::GlyphRemapper;

use super::pages::packed;
use super::typesetting::{FONT, Glyph};

/// Six letters in front of its name say that a font is not complete.
const NAME: Name = Name(b"JIRLEE+Vazirmatn");
const ENCODING: Name = Name(b"Identity-H");
const SYSTEM: SystemInfo = SystemInfo { registry: Str(b"Adobe"), ordering: Str(b"Identity"), supplement: 0 };

/// Gives each letter a number of its own. The same shape may stand for different letters, and then has as many
/// numbers: this is how a program that copies text out of the file knows which one was meant.
#[derive(Default)]
pub struct Letters {
    numbers: HashMap<(u16, String), u16>,
    /// In the order of their numbers, which begin with 1.
    used: Vec<Letter>,
}

struct Letter {
    shape: u16,
    text: String,
    width: f32,
}

impl Letters {
    /// The number of a letter, and how far it moves the next one.
    pub fn number(&mut self, glyph: &Glyph) -> (u16, f32) {
        let next = u16::try_from(self.used.len() + 1).unwrap_or(0);
        let number = *self.numbers.entry((glyph.id, glyph.text.clone())).or_insert(next);
        if number == next && next != 0 {
            self.used.push(Letter { shape: glyph.id, text: glyph.text.clone(), width: glyph.width });
        }
        let width = usize::from(number).checked_sub(1).map_or(0.0, |place| self.used[place].width);
        (number, width)
    }

    /// Writes the font into the file under this address.
    pub fn write(&self, pdf: &mut Pdf, font: Ref, mut address: impl FnMut() -> Ref) {
        let [letters, descriptor, shapes, places, texts] = std::array::from_fn(|_| address());
        pdf.type0_font(font).base_font(NAME).encoding_predefined(ENCODING).descendant_font(letters).to_unicode(texts);

        let mut kept = GlyphRemapper::new();
        let shape_of: Vec<u8> =
            std::iter::once(0).chain(self.used.iter().map(|letter| letter.shape)).flat_map(|shape| kept.remap(shape).to_be_bytes()).collect();
        pdf.stream(places, &packed(&shape_of)).filter(Filter::FlateDecode);

        let mut cid = pdf.cid_font(letters);
        cid.subtype(CidFontType::Type2).base_font(NAME).system_info(SYSTEM).font_descriptor(descriptor).cid_to_gid_map_stream(places);
        cid.widths().consecutive(1, self.used.iter().map(|letter| letter.width));
        cid.finish();

        // only a program that replaces the font by another one looks at these
        pdf.font_descriptor(descriptor)
            .name(NAME)
            .flags(FontFlags::SYMBOLIC)
            .bbox(Rect::new(-500.0, -600.0, 2000.0, 1200.0))
            .italic_angle(0.0)
            .ascent(1025.0)
            .descent(-540.0)
            .cap_height(700.0)
            .stem_v(80.0)
            .font_file2(shapes);
        let small = subsetter::subset(FONT, 0, &kept).unwrap_or_else(|_| FONT.to_vec());
        pdf.stream(shapes, &packed(&small)).filter(Filter::FlateDecode).pair(Name(b"Length1"), small.len() as i32);

        let mut meanings = UnicodeCmap::new(Name(b"Jirlee"), SYSTEM);
        for (letter, number) in self.used.iter().zip(1u16..) {
            meanings.pair_with_multiple(number, letter.text.chars());
        }
        pdf.cmap(texts, &packed(&meanings.finish())).filter(Filter::FlateDecode);
    }
}
