//! An icon an application brings: a PNG or an SVG, told by its bytes, and
//! the folder of the icon theme its size belongs in.

/// The largest icon kept.
pub const LARGEST: usize = 4 * 1024 * 1024;

/// The longest side of one that is pixels: decoded, a larger one takes
/// hundreds of megabytes of whatever shows it.
const SIDE: u32 = 1024;

/// The sizes an icon theme has a folder for.
const SIZES: [u32; 11] = [16, 22, 24, 32, 48, 64, 96, 128, 192, 256, 512];

/// An application's icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub bytes: Vec<u8>,
    /// Its longer side in pixels; none for a drawing.
    side: Option<u32>,
}

impl Icon {
    /// `bytes` as an icon, where they are a PNG's or an SVG's.
    pub fn of(bytes: Vec<u8>) -> Option<Self> {
        if bytes.is_empty() || bytes.len() > LARGEST {
            return None;
        }
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            let at = |from: usize| -> Option<u32> {
                Some(u32::from_be_bytes(
                    bytes.get(from..from + 4)?.try_into().ok()?,
                ))
            };
            let side = at(16)?.max(at(20)?);
            return (side > 0 && side <= SIDE).then_some(Icon {
                side: Some(side),
                bytes,
            });
        }
        let head = &bytes[..bytes.len().min(4096)];
        let drawing = std::str::from_utf8(&bytes).is_ok() && head.windows(4).any(|w| w == b"<svg");
        drawing.then_some(Icon { bytes, side: None })
    }

    pub fn extension(&self) -> &'static str {
        if self.side.is_some() { "png" } else { "svg" }
    }

    /// The folder of the theme (`hicolor/<folder>/apps`): the size at
    /// least its own.
    pub fn folder(&self) -> String {
        match self.side {
            None => "scalable".to_owned(),
            Some(side) => {
                let fits = SIZES.iter().find(|at| **at >= side).unwrap_or(&512);
                format!("{fits}x{fits}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_is_told_by_its_bytes() {
        let png = crate::fixtures::png(48);
        assert_eq!(Icon::of(png).unwrap().folder(), "48x48");
        let svg = b"<?xml version=\"1.0\"?><svg xmlns=\"x\"/>".to_vec();
        assert_eq!(Icon::of(svg).unwrap().extension(), "svg");
        assert_eq!(Icon::of(b"GIF89a".to_vec()), None);
        assert_eq!(Icon::of(vec![0; LARGEST + 1]), None);
        Icon::of(crate::fixtures::png(1024)).unwrap();
        assert_eq!(Icon::of(crate::fixtures::png(1025)), None);
    }
}
