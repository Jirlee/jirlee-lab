//! Paints the microphone and the light behind it. The renderer would work out vector pictures and gradients again
//! for every frame, which takes longer than everything else in the window together. Here each is painted once
//! for each size.

use std::cell::RefCell;
use std::collections::HashMap;

use slint::{Color, Global, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::ui::Painted;

/// What the files say about the size and the tilt, which is replaced by what is needed.
const SIZE: &str = r#"width="128" height="128""#;
const TILT: &str = "rotate(0 256 256)";

/// The colours in the file, and what they become while somebody is being heard.
const LIVE: [(&str, &str); 3] = [("#12a5c9", "#ff7a6b"), ("#2f64e0", "#e5243f"), ("#7442d6", "#a30b2a")];

thread_local! {
    /// By the size, the tilt in degrees, and whether somebody is being heard.
    static MICROPHONES: RefCell<HashMap<(i32, i32, bool), Image>> = RefCell::default();
    static LIGHTS: RefCell<HashMap<(u32, i32), Image>> = RefCell::default();
}

/// Lets a window show the emblem.
pub fn connect<'a, W>(window: &'a W)
where
    Painted<'a>: Global<'a, W>,
{
    let painted = Painted::get(window);
    painted.on_microphone(|pixels, tilt, live| {
        MICROPHONES.with_borrow_mut(|done| done.entry((pixels, tilt, live)).or_insert_with(|| microphone(pixels, tilt, live).unwrap_or_default()).clone())
    });
    painted.on_ring(|pixels, done, track| ring(pixels, done, track).unwrap_or_default());
    painted
        .on_light(|color, pixels| LIGHTS.with_borrow_mut(|done| done.entry((color.as_argb_encoded(), pixels)).or_insert_with(|| light(color, pixels)).clone()));
}

/// The microphone, as many pixels wide and high.
fn microphone(pixels: i32, tilt: i32, live: bool) -> Option<Image> {
    let file = include_str!("../assets/microphone.svg");
    let mut picture = file.replacen(SIZE, &format!(r#"width="{pixels}" height="{pixels}""#), 1).replacen(TILT, &format!("rotate({tilt} 256 256)"), 1);
    if live {
        picture = LIVE.iter().fold(picture, |picture, (from, to)| picture.replace(from, to));
    }
    paint(&picture)
}

/// Turns a vector picture into pixels.
fn paint(picture: &str) -> Option<Image> {
    let image = Image::load_from_svg_data(picture.as_bytes()).ok()?;
    Some(Image::from_rgba8_premultiplied(image.to_rgba8_premultiplied()?))
}

/// A ring that fills from the top, in the colours of the microphone at rest.
fn ring(pixels: i32, done: i32, track: Color) -> Option<Image> {
    const LENGTH: f32 = std::f32::consts::TAU * 244.0;
    let [from, middle, to] = LIVE.map(|(at_rest, _)| at_rest);
    let (filled, track) = (LENGTH * done.clamp(0, 100) as f32 / 100.0, [track.red(), track.green(), track.blue()]);
    let [red, green, blue] = track;
    let picture = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{pixels}" height="{pixels}" viewBox="0 0 512 512" fill="none" stroke-width="10">
        <linearGradient id="c" x2="1" y2="1"><stop stop-color="{from}"/><stop offset=".5" stop-color="{middle}"/><stop offset="1" stop-color="{to}"/></linearGradient>
        <circle cx="256" cy="256" r="244" stroke="rgb({red},{green},{blue})"/>
        <circle cx="256" cy="256" r="244" stroke="url(#c)" stroke-linecap="round" stroke-dasharray="{filled} 9999" transform="rotate(-90 256 256)"/></svg>"#
    );
    paint(&picture)
}

/// Light of this colour that fades towards the edge.
fn light(color: Color, pixels: i32) -> Image {
    let size = pixels.max(1).cast_unsigned();
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
    let middle = f64::from(size - 1) / 2.0;
    for (i, pixel) in buffer.make_mut_slice().iter_mut().enumerate() {
        let across = |at: usize| (at as f64 - middle) / middle.max(1.0);
        let (x, y) = (across(i % size as usize), across(i / size as usize));
        // smooth in the middle and at the edge, where an even slope would show a ring
        let strength = (1.0 - (x * x + y * y)).max(0.0).powi(3) * f64::from(color.alpha()) / 255.0;
        let shade = |part: u8| (f64::from(part) * strength).round() as u8;
        *pixel = Rgba8Pixel::new(shade(color.red()), shade(color.green()), shade(color.blue()), shade(255));
    }
    Image::from_rgba8_premultiplied(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_microphone_has_the_size_the_tilt_and_the_colour_it_should() {
        let [upright, tilted, live] =
            [(0, false), (8, false), (0, true)].map(|(tilt, live)| microphone(60, tilt, live).unwrap().to_rgba8_premultiplied().unwrap());
        assert_eq!((upright.width(), upright.height()), (60, 60));
        assert_ne!(upright.as_bytes(), tilted.as_bytes());
        let middle = |picture: &SharedPixelBuffer<Rgba8Pixel>| picture.as_slice()[30 * 60 + 28];
        assert!(middle(&upright).b > middle(&upright).r, "blue at rest");
        assert!(middle(&live).r > middle(&live).b, "red while it listens");
        assert_eq!(upright.as_slice()[0].a, 0, "nothing behind it");
    }

    #[test]
    fn light_is_strong_in_the_middle_and_gone_at_the_edge() {
        let image = light(Color::from_argb_u8(100, 200, 0, 0), 101).to_rgba8_premultiplied().unwrap();
        let pixels = image.as_slice();
        assert_eq!(pixels[50 * 101 + 50], Rgba8Pixel::new(78, 0, 0, 100));
        assert_eq!((pixels[0].a, pixels[50 * 101].a), (0, 0));
    }
}
