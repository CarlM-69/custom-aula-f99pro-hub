pub(super) const SIZE: u32 = 64;

pub(super) fn pixels() -> Vec<u8> {
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let edge_x = x.min(SIZE - 1 - x);
            let edge_y = y.min(SIZE - 1 - y);
            let radius: u32 = 13;
            let corner =
                radius.saturating_sub(edge_x).pow(2) + radius.saturating_sub(edge_y).pow(2);
            let background = if corner <= radius.pow(2) {
                [16, 34, 45, 255]
            } else {
                [0, 0, 0, 0]
            };
            let pixel = if (11..53).contains(&x) && (19..45).contains(&y) {
                if !(14..50).contains(&x) || !(22..42).contains(&y) {
                    [72, 232, 193, 255]
                } else if (25..35).contains(&y) && (x - 14) % 7 < 4 && (y - 25) % 6 < 4
                    || (25..44).contains(&x) && (37..39).contains(&y)
                {
                    [111, 241, 210, 255]
                } else {
                    background
                }
            } else {
                background
            };
            rgba.extend(pixel);
        }
    }
    rgba
}
