//! Every drawing that's needed more than once. They're made in the background when Splat starts, so nothing has to be drawn while something's moving.
use crate::{art::{self, Ammo, ALL, TAKES}, ink::Image, mac::*};
use std::{cell::RefCell, collections::HashMap, sync::{LazyLock, Mutex}};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Art { /** On the shelf. */ Toy(Ammo, usize), /** In the pouch and in the air: a thinner line, since it's bigger. */ Ball(Ammo, usize), Curl(Ammo), Crumb(Ammo), Flash, Glow, Arm, Dot, Patch, Stall, Puff(usize), Sweat }
use Art::*;
impl Art {
    fn draw(self) -> Image {
        match self { Toy(a, k) => a.toy(6.4, k), Ball(a, k) => a.toy(4.6, k), Curl(a) => a.curl(), Crumb(a) => a.crumb(), Flash => art::burst(art::SUN, 13, 3.), Glow => art::burst(art::SUN, 11, 7.), Arm => art::arm(0), Dot => art::dot(), Patch => art::patch(), Stall => art::stall(), Puff(k) => art::puff(k), Sweat => art::sweat() }
    }
    pub fn pic(self) -> Pic {
        thread_local!(static PICS: RefCell<HashMap<Art, Pic>> = RefCell::default());
        if let Some(p) = PICS.with_borrow(|p| p.get(&self).cloned()) { return p }
        let ready = READY.lock().unwrap().remove(&self); let p = pic(&ready.unwrap_or_else(|| self.draw())); PICS.with_borrow_mut(|m| m.insert(self, p.clone())); p
    }
}
static READY: LazyLock<Mutex<HashMap<Art, Image>>> = LazyLock::new(Mutex::default);
pub fn warm() {
    std::thread::spawn(|| {
        let mut all = vec![Stall, Arm, Dot, Patch, Glow, Flash, Sweat]; all.extend((0..3).map(Puff)); for a in ALL { for k in 0..TAKES { all.extend([Toy(a, k), Ball(a, k)]) } all.extend([Curl(a), Crumb(a)]) }
        for a in all { let i = a.draw(); READY.lock().unwrap().insert(a, i); }
    });
}
