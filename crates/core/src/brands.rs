//! Looks in the colours of brands that make things to play with. Only what anybody can see of them: a colour, how dark the
//! ground is, and how sharp the corners are. Nothing here is made by them.
use crate::color::{readable, rgb, Color};
use crate::config::{Brand, Look};

struct Parts {
    name: &'static str,
    /// As on their own pages.
    colour: u32,
    /// What the glass is tinted with in the dark look. This and the corners tell those apart that share a red.
    ground: u32,
    corners: f32,
}
const fn parts(name: &'static str, colour: u32, ground: u32, corners: f32) -> Option<Parts> {
    Some(Parts { name, colour, ground, corners })
}

impl Brand {
    const fn parts(self) -> Option<Parts> {
        match self {
            Brand::None => None,
            Brand::Logitech => parts("Logitech G", 0x00b8fc, 0x101c23, 100.0),
            Brand::Razer => parts("Razer", 0x44d62c, 0x09150a, 20.0),
            Brand::SteelSeries => parts("SteelSeries", 0xff5200, 0x1b130d, 60.0),
            Brand::Havit => parts("Havit", 0xda3a2a, 0x271814, 100.0),
            Brand::Rampage => parts("Rampage", 0xff0000, 0x181818, 90.0),
            Brand::Asus => parts("ASUS", 0x006ce1, 0x0a1729, 80.0),
            Brand::AsusRog => parts("ASUS ROG", 0xff1929, 0x21080e, 0.0),
            Brand::Msi => parts("MSI", 0xff0000, 0x000000, 15.0),
        }
    }
    /// Names are the same in every language. Without a brand there is none.
    pub fn name(self) -> Option<&'static str> {
        self.parts().map(|p| p.name)
    }
    /// Their colour, as much lighter as it takes to be read on dark glass.
    pub fn accent(self) -> Option<Color> {
        self.parts().map(|p| readable(rgb(p.colour)))
    }
    pub fn ground(self) -> Option<Color> {
        self.parts().map(|p| rgb(p.ground))
    }
}
impl Look {
    /// Colour and corners can still be changed afterwards. Without a brand they are as they were at first.
    pub fn wear(&mut self, brand: Brand) {
        let usual = Look::default();
        self.brand = brand;
        self.accent = brand.accent().map_or(usual.accent, Color::hex);
        self.corners = brand.parts().map_or(usual.corners, |p| p.corners);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Palette;
    use crate::config::Config;

    #[test]
    fn a_brand_is_put_on_and_taken_off() {
        let mut c = Config::default();
        c.look.tint = 0.8;
        c.look.wear(Brand::Razer);
        assert_eq!((c.look.brand, c.look.accent.as_str(), c.look.corners, c.look.tint), (Brand::Razer, "#44d62c", 20.0, 0.8));
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).look, c.look, "it is there after a restart");
        c.look.wear(Brand::None);
        assert_eq!(c.look, Look { tint: 0.8, ..Look::default() });
        // From a version that knows more of them: no brand, and the rest is kept.
        let c = Config::parse("[look]\nbrand = 'corsair'\ntint = 0.8\n");
        assert_eq!((c.look.brand, c.look.tint), (Brand::None, 0.8));
    }
    #[test]
    fn everything_can_be_read_in_every_brand() {
        for b in Brand::ALL.iter().filter(|b| **b != Brand::None) {
            let (accent, ground) = (b.accent().unwrap(), b.ground().unwrap());
            let p = Palette::new(true, accent, 0.62).on_ground(Some(ground), 0.62);
            assert!(accent.contrast(p.solid) >= 4.5, "{b:?} {}", accent.contrast(p.solid));
            assert!(p.text.contrast(p.solid) >= 12.0 && p.on_accent.contrast(accent) >= 4.5, "{b:?}");
            // By day there is no dark ground.
            let day = Palette::new(false, accent, 0.62);
            assert!(day.on_ground(Some(ground), 0.62) == day && day.accent.contrast(Color::WHITE) >= 4.5, "{b:?}");
        }
    }
    #[test]
    fn no_two_brands_look_the_same() {
        let all: Vec<_> = Brand::ALL.iter().filter_map(|b| Some((b.name()?, b.ground()?.hex(), b.parts()?.corners as i32, b.accent()?.hex()))).collect();
        assert_eq!(all.len(), Brand::ALL.len() - 1);
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a.0 != b.0 && a.1 != b.1 && (a.2, &a.3) != (b.2, &b.3)), "{a:?}");
        }
    }
}
