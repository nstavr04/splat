//! The files as a little pile of pictures: real previews once macOS has made them, icons until then.
use crate::{art::Ammo, mac::*, stock::Art};
use block2::RcBlock;
use objc2::{rc::Retained, AnyThread};
use objc2_app_kit::*;
use objc2_core_graphics::*;
use objc2_foundation::NSError;
use objc2_quick_look_thumbnailing::*;
use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}};

thread_local!(static PREVIEWS: RefCell<HashMap<PathBuf, Option<Retained<NSImage>>>> = RefCell::default());

/// Asks macOS for previews of the first few. `sling` and `mess` are told when one arrives.
pub fn preview(files: &[PathBuf]) {
    for f in files.iter().take(3) {
        if PREVIEWS.with_borrow(|p| p.contains_key(f)) { continue }
        PREVIEWS.with_borrow_mut(|p| { if p.len() > 40 { p.clear() } p.insert(f.clone(), None) });
        let path = f.clone();
        let done = RcBlock::new(move |t: *mut QLThumbnailRepresentation, _: *mut NSError| {
            let Some(t) = (unsafe { t.as_ref() }) else { return }; let (i, path) = (Carry(unsafe { t.CGImage() }), path.clone());
            on_main(move || {
                let i = i; let (w, h) = (CGImage::width(Some(&i.0)) as f64, CGImage::height(Some(&i.0)) as f64);
                PREVIEWS.with_borrow_mut(|p| p.insert(path, Some(image(&i.0, w, h)))); crate::sling::repaint(); crate::mess::repaint();
            });
        });
        unsafe {
            let r = QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(QLThumbnailGenerationRequest::alloc(), &url(f), objc2_core_foundation::CGSize { width: 220., height: 220. }, 2., QLThumbnailGenerationRequestRepresentationTypes::Thumbnail);
            QLThumbnailGenerator::sharedGenerator().generateBestRepresentationForRequest_completionHandler(&r, &done);
        }
    }
}
pub fn icon(f: &Path) -> Retained<NSImage> { NSWorkspace::sharedWorkspace().iconForFile(&ns(&f.to_string_lossy())) }
pub fn title(files: &[PathBuf]) -> String {
    if files.len() != 1 { return format!("{} files", files.len()) }
    shorten(&name(&files[0]))
}
/// Long names lose their middle, so you still see what kind of file it is.
pub fn shorten(s: &str) -> String {
    let n: Vec<char> = s.chars().collect(); if n.len() <= 34 { return s.into() }
    n[..18].iter().chain(['…'].iter()).chain(&n[n.len() - 12..]).collect()
}
/// Draws the pile centred on `at`, into the current picture.
pub fn draw_pile(files: &[PathBuf], c: &CGContext, x: f64, y: f64, s: f64) {
    let many = files.len() > 1;
    for (i, f) in files.iter().take(3).enumerate().rev() {
        let seen = PREVIEWS.with_borrow(|p| p.get(f).cloned().flatten()); let real = seen.is_some(); let pic = seen.unwrap_or_else(|| icon(f));
        let (z, side) = (pic.size(), s * if many { 0.78 } else { 1. }); let k = side / z.width.max(z.height).max(1.); let (w, h) = (z.width * k, z.height * k);
        CGContext::save_g_state(Some(c));
        CGContext::translate_ctm(Some(c), x + if many { s * [0., 0.2, -0.2][i] } else { 0. }, y - if many && i > 0 { s * 0.02 } else { 0. });
        CGContext::rotate_ctm(Some(c), if many { [-3f64, -14., 13.][i] } else { -5. }.to_radians());
        // On a white card with a black line round it, like everything else.
        let (b, m, line) = (rect(-w / 2., -h / 2., w, h), s * if real { 0.035 } else { 0.05 }, (s * 0.024).max(2.6)); let card = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(-w / 2. - m, -h / 2. - m, w + 2. * m, h + 2. * m), s * 0.045, s * 0.045);
        NSColor::whiteColor().setFill(); card.fill(); color(crate::ink::LINE, 1.).setStroke(); card.setLineWidth(line); card.stroke();
        pic.drawInRect(b); CGContext::restore_g_state(Some(c));
    }
}
/// The files stuck in a snowball, tomato, egg or slime. 390 pixels square; `take` is which drawing of it.
pub fn ball(files: &[PathBuf], a: Ammo, take: usize) -> Pic {
    let toy = Art::Ball(a, take).pic(); if files.is_empty() { return toy } draw(390., 390., 1., |c| { CGContext::draw_image(Some(c), rect(0., 0., 390., 390.), Some(&toy)); draw_pile(files, c, 197., 178., 160.) })
}
