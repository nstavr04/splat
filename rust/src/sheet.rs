//! Pixels in memory that the app and the graphics chip share, so showing a full-screen drawing doesn't mean copying it across.
//! There are three of them, taking turns: the one on screen is never written to.
use crate::{ink::{rows, Image}, mac::*};
use objc2::runtime::AnyObject;
use objc2_foundation::*;
use objc2_core_graphics::*;
use objc2_quartz_core::CALayer;
use std::{ffi::c_void, ptr::null_mut};

type Ref = *mut c_void;
type Part = [usize; 4];
#[link(name = "IOSurface", kind = "framework")]
extern "C" {
    fn IOSurfaceCreate(p: *const NSDictionary) -> Ref;
    fn IOSurfaceLock(s: Ref, o: u32, seed: *mut u32) -> i32;
    fn IOSurfaceUnlock(s: Ref, o: u32, seed: *mut u32) -> i32;
    fn IOSurfaceGetBaseAddress(s: Ref) -> *mut c_void;
    fn IOSurfaceGetBytesPerRow(s: Ref) -> usize;
    fn IOSurfaceIsInUse(s: Ref) -> bool;
    fn IOSurfaceSetValue(s: Ref, k: *const NSString, v: *const c_void);
    fn CGColorSpaceCopyPropertyList(c: *const CGColorSpace) -> *const c_void;
    fn CFRelease(c: *const c_void);
}
struct Page { s: Ref, /** What has changed since this one was last written. */ stale: Option<Part> }
impl Drop for Page { fn drop(&mut self) { unsafe { CFRelease(self.s) } } }
pub struct Sheet { w: usize, h: usize, pages: Vec<Page>, on: usize }
unsafe impl Send for Sheet {}
pub fn join(a: Option<Part>, b: Part) -> Part { a.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) }
impl Sheet {
    pub fn new(w: usize, h: usize) -> Option<Sheet> {
        let n = |v: usize| NSNumber::new_usize(v); let d = NSDictionary::from_retained_objects(&[&*ns("IOSurfaceWidth"), &*ns("IOSurfaceHeight"), &*ns("IOSurfaceBytesPerElement"), &*ns("IOSurfacePixelFormat")], &[n(w), n(h), n(4), n(u32::from_be_bytes(*b"BGRA") as usize)]);
        let mut pages = vec![]; for _ in 0..3 { unsafe {
            let s = IOSurfaceCreate((&*d as *const NSDictionary<NSString, NSNumber>).cast()); if s.is_null() { return None }
            if let Some(c) = CGColorSpace::with_name(Some(kCGColorSpaceSRGB)) { let l = CGColorSpaceCopyPropertyList(&*c); if !l.is_null() { IOSurfaceSetValue(s, &*ns("IOSurfaceColorSpace"), l); CFRelease(l) } }
            pages.push(Page { s, stale: Some([0, 0, w, h]) })
        } } Some(Sheet { w, h, pages, on: 0 })
    }
    /// Writes the changed part of a drawing on the next free page.
    pub fn put(&mut self, i: &Image, b: Part) {
        debug_assert!(i.w == self.w && i.h == self.h); for p in &mut self.pages { p.stale = Some(join(p.stale, b)) }
        let n = self.pages.len(); self.on = (1..n).map(|k| (self.on + k) % n).find(|k| unsafe { !IOSurfaceIsInUse(self.pages[*k].s) }).unwrap_or((self.on + 1) % n);
        self.write(self.on, i)
    }
    /// Brings the spare pages up to date too, so the next small change is only a small copy.
    pub fn settle(&mut self, i: &Image) { for k in 0..self.pages.len() { if unsafe { !IOSurfaceIsInUse(self.pages[k].s) } { self.write(k, i) } } }
    fn write(&mut self, k: usize, i: &Image) {
        let p = &mut self.pages[k]; let Some(b) = p.stale.take() else { return };
        unsafe {
            if IOSurfaceLock(p.s, 0, null_mut()) != 0 { p.stale = Some(b); return } let across = IOSurfaceGetBytesPerRow(p.s) / 4;
            let all = std::slice::from_raw_parts_mut(IOSurfaceGetBaseAddress(p.s).cast::<u32>().add(b[1] * across), (b[3] - b[1]) * across);
            rows(all, across, |y, row| { let y = (y + b[1]) * i.w; for (d, s) in row[b[0]..b[2]].iter_mut().zip(&i.px[y + b[0]..y + b[2]]) { *d = (s & 0xff00ff00) | (s >> 16 & 255) | (s & 255) << 16 } });
            IOSurfaceUnlock(p.s, 0, null_mut());
        }
    }
    pub fn show(&self, l: &CALayer) { unsafe { l.setContents(Some(&*self.pages[self.on].s.cast::<AnyObject>())) } }
}
