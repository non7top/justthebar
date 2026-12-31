//! What the now playing widget draws over its cover, and whose volume its wheel turns.
use crate::icon::{downscale, Icon};

/// Where the player's icon goes on a cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    BottomRight,
    /// For the large cover, whose bottom is under the title.
    TopRight,
}

/// The cover (premultiplied BGRA, `size` pixels square) with the player's icon in a corner, or
/// without a cover the icon alone in the middle; none when there is neither.
pub fn face(
    cover: Option<&[u8]>,
    size: u32,
    icon: Option<&Icon>,
    corner: Corner,
) -> Option<Vec<u8>> {
    let side = size as usize;
    let cover = cover.filter(|c| c.len() == side * side * 4);
    let Some(icon) = icon.filter(|i| {
        i.width > 0 && i.height > 0 && i.bgra.len() == (i.width * i.height * 4) as usize
    }) else {
        return cover.map(<[u8]>::to_vec);
    };
    let (mut out, small, at) = match cover {
        Some(cover) => {
            let small = size * 3 / 8;
            let edge = size - small - size / 32;
            let top = match corner {
                Corner::BottomRight => edge,
                Corner::TopRight => size / 32,
            };
            (cover.to_vec(), small, (edge, top))
        }
        None => {
            let small = size * 5 / 8;
            let edge = (size - small) / 2;
            (vec![0; side * side * 4], small, (edge, edge))
        }
    };
    let scaled = scale(icon, small);
    for (y, row) in scaled.chunks_exact(small as usize * 4).enumerate() {
        let start = ((at.1 as usize + y) * side + at.0 as usize) * 4;
        for (under, over) in out[start..]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(row.as_chunks::<4>().0)
        {
            let through = 255 - u16::from(over[3]);
            for (channel, &new) in under.iter_mut().zip(over) {
                let kept = (u16::from(*channel) * through + 127) / 255;
                *channel = new.saturating_add(kept as u8);
            }
        }
    }
    Some(out)
}

/// The icon as `side` pixels square.
fn scale(icon: &Icon, side: u32) -> Vec<u8> {
    downscale(&icon.bgra, icon.width, icon.height, side, side).unwrap_or_else(|| {
        // Larger than the icon, where the nearest pixel is good enough.
        (0..side * side)
            .flat_map(|i| {
                let x = i % side * icon.width / side;
                let y = i / side * icon.height / side;
                let at = ((y * icon.width + x) * 4) as usize;
                icon.bgra[at..at + 4].iter().copied()
            })
            .collect()
    })
}

/// The cover (premultiplied BGRA, `size` pixels square), darkened under the mark of what a click
/// does: two bars to pause, a triangle to play on. Without a cover, the mark on a dark square.
pub fn marked_cover(cover: Option<&[u8]>, size: u32, paused: bool) -> Vec<u8> {
    const SHADE: f32 = 0.55;
    let side = size as usize;
    let mut out = match cover {
        Some(cover) if cover.len() == side * side * 4 => cover.to_vec(),
        _ => [0, 0, 0, 255].repeat(side * side),
    };
    for (i, pixel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = ((i % side) as f32 + 0.5) / size as f32;
        let y = ((i / side) as f32 + 0.5) / size as f32;
        let mark = if paused {
            // Narrows from its left side to a point on the right.
            (0.36..0.72).contains(&x) && (y - 0.5).abs() <= 0.22 * (0.72 - x) / 0.36
        } else {
            (0.28..0.72).contains(&y) && ((0.32..0.44).contains(&x) || (0.56..0.68).contains(&x))
        };
        if mark {
            pixel.copy_from_slice(&[255, 255, 255, 255]);
        } else {
            for channel in &mut pixel[..3] {
                *channel = (f32::from(*channel) * (1.0 - SHADE)) as u8;
            }
        }
    }
    out
}

/// Whether the process with the executable `exe` is the player that Windows calls `app_id`.
pub fn plays_for(app_id: &str, exe: &str) -> bool {
    // Firefox goes by a hash of where it is installed; these are of the two default folders.
    const FIREFOX: [&str; 2] = ["308046b0af4a39cb", "e7cf176e110c211b"];
    let app = app_id.to_lowercase();
    let exe = exe.to_lowercase();
    let stem = exe.strip_suffix(".exe").unwrap_or(&exe);
    if stem.is_empty() {
        return false;
    }
    if stem == "firefox" && FIREFOX.contains(&app.as_str()) {
        return true;
    }
    let name = app.rsplit(['!', '\\']).next().unwrap_or(&app);
    name.strip_suffix(".exe").unwrap_or(name) == stem
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(picture: &[u8], x: usize, y: usize) -> [u8; 4] {
        let at = (y * 64 + x) * 4;
        picture[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn a_playing_cover_gets_two_bars_and_a_paused_one_a_triangle() {
        let cover = [200, 100, 50, 255].repeat(64 * 64);
        let playing = marked_cover(Some(&cover), 64, false);
        assert_eq!(pixel(&playing, 24, 32), [255; 4]);
        assert_eq!(pixel(&playing, 32, 32), [90, 45, 22, 255]);
        let paused = marked_cover(Some(&cover), 64, true);
        assert_eq!(pixel(&paused, 32, 32), [255; 4]);
        assert_eq!(pixel(&paused, 44, 22), [90, 45, 22, 255]);
        assert_eq!(pixel(&marked_cover(None, 64, false), 0, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn the_player_icon_sits_in_a_corner_of_the_cover() {
        let cover = [200, 100, 50, 255].repeat(64 * 64);
        let icon = Icon {
            id: 0,
            width: 32,
            height: 32,
            bgra: [0, 0, 255, 255].repeat(32 * 32),
        };
        let low = face(Some(&cover), 64, Some(&icon), Corner::BottomRight).unwrap();
        assert_eq!(pixel(&low, 50, 50), [0, 0, 255, 255]);
        assert_eq!(pixel(&low, 50, 10), [200, 100, 50, 255]);
        assert_eq!(pixel(&low, 63, 63), [200, 100, 50, 255]);
        let high = face(Some(&cover), 64, Some(&icon), Corner::TopRight).unwrap();
        assert_eq!(pixel(&high, 50, 10), [0, 0, 255, 255]);
        assert_eq!(pixel(&high, 50, 50), [200, 100, 50, 255]);
    }

    #[test]
    fn without_a_cover_the_icon_stands_alone() {
        let icon = Icon {
            id: 0,
            width: 2,
            height: 2,
            bgra: [0, 128, 0, 128].repeat(4),
        };
        let alone = face(None, 64, Some(&icon), Corner::BottomRight).unwrap();
        assert_eq!(pixel(&alone, 32, 32), [0, 128, 0, 128]);
        assert_eq!(pixel(&alone, 2, 2), [0; 4]);
        assert_eq!(face(None, 64, None, Corner::BottomRight), None);
        let cover = [9; 64 * 64 * 4];
        assert_eq!(
            face(Some(&cover), 64, None, Corner::BottomRight).unwrap(),
            cover
        );
    }

    #[test]
    fn a_player_is_known_by_its_app_id() {
        assert!(plays_for("Spotify.exe", "Spotify.exe"));
        assert!(plays_for("MSEdge", "msedge.exe"));
        assert!(plays_for("Vendor.Player_abc!Player", "player.exe"));
        assert!(plays_for("308046B0AF4A39CB", "firefox.exe"));
        assert!(!plays_for("Chrome", "msedge.exe"));
        assert!(!plays_for("Chrome", ""));
    }
}
