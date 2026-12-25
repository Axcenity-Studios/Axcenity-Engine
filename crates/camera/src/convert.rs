//! Turning what cameras send into RGB: YUYV (4:2:2, as most webcams send
//! small pictures uncompressed) and Motion JPEG (most webcams' only way to
//! send 720p at 30 a second).

/// YUYV (`Y0 U Y1 V` for each two pixels, BT.601 studio range) as RGB.
pub fn yuyv_to_rgb(yuyv: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    if w % 2 != 0 || yuyv.len() < w * h * 2 {
        return None;
    }
    let mut rgb = vec![0u8; w * h * 3];
    for (pair, out) in yuyv
        .chunks_exact(4)
        .take(w * h / 2)
        .zip(rgb.chunks_exact_mut(6))
    {
        let (u, v) = (f32::from(pair[1]) - 128.0, f32::from(pair[3]) - 128.0);
        out[..3].copy_from_slice(&ycc(pair[0], u, v));
        out[3..].copy_from_slice(&ycc(pair[2], u, v));
    }
    Some(rgb)
}

/// NV12 (a full-size Y plane, then a half-size plane of `U V` pairs; how
/// Windows cameras often send pictures) as RGB.
pub fn nv12_to_rgb(nv12: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    if w % 2 != 0 || h % 2 != 0 || nv12.len() < w * h * 3 / 2 {
        return None;
    }
    let (luma, chroma) = nv12.split_at(w * h);
    let mut rgb = vec![0u8; w * h * 3];
    for (row, out) in rgb.chunks_exact_mut(w * 3).enumerate() {
        for (x, px) in out.chunks_exact_mut(3).enumerate() {
            let uv = (row / 2) * w + (x / 2) * 2;
            let (u, v) = (
                f32::from(chroma[uv]) - 128.0,
                f32::from(chroma[uv + 1]) - 128.0,
            );
            px.copy_from_slice(&ycc(luma[row * w + x], u, v));
        }
    }
    Some(rgb)
}

/// One BT.601 studio-range pixel as RGB (`u`, `v` already less 128).
fn ycc(y: u8, u: f32, v: f32) -> [u8; 3] {
    let y = (f32::from(y) - 16.0) * 1.164;
    [y + 1.596 * v, y - 0.392 * u - 0.813 * v, y + 2.017 * u]
        .map(|c| c.round().clamp(0.0, 255.0) as u8)
}

/// A Motion JPEG picture as RGB, with its size. Webcams often leave out
/// the Huffman tables (every picture uses the standard ones), which plain
/// JPEG decoders need, so those are put back first.
pub fn mjpeg_to_rgb(jpeg: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let whole;
    let bytes = if has_huffman_tables(jpeg) {
        jpeg
    } else {
        whole = with_standard_tables(jpeg)?;
        &whole
    };
    let picture = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?;
    let rgb = picture.to_rgb8();
    let (w, h) = rgb.dimensions();
    Some((w, h, rgb.into_raw()))
}

/// Whether the JPEG has a DHT segment before its picture data.
fn has_huffman_tables(jpeg: &[u8]) -> bool {
    segments(jpeg).any(|(marker, _)| marker == 0xC4)
}

/// The JPEG's segments before its picture data: (marker, start of the
/// marker in the bytes).
fn segments(jpeg: &[u8]) -> impl Iterator<Item = (u8, usize)> + '_ {
    let mut at = 2;
    std::iter::from_fn(move || {
        if at + 4 > jpeg.len() || jpeg[at] != 0xFF {
            return None;
        }
        let marker = jpeg[at + 1];
        let start = at;
        if marker == 0xDA {
            // Start of the picture data: nothing after it is a header.
            at = jpeg.len();
            return Some((marker, start));
        }
        let length = usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
        at += 2 + length;
        Some((marker, start))
    })
}

/// `jpeg` with the standard Huffman tables put in before its picture data.
fn with_standard_tables(jpeg: &[u8]) -> Option<Vec<u8>> {
    if jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return None;
    }
    let (_, sos) = segments(jpeg).find(|&(marker, _)| marker == 0xDA)?;
    let tables = standard_tables();
    let mut out = Vec::with_capacity(jpeg.len() + tables.len());
    out.extend_from_slice(&jpeg[..sos]);
    out.extend_from_slice(&tables);
    out.extend_from_slice(&jpeg[sos..]);
    Some(out)
}

/// The JPEG standard's example Huffman tables (ITU T.81, Annex K.3), as one
/// DHT segment: what Motion JPEG pictures without tables use.
fn standard_tables() -> Vec<u8> {
    const DC_LUMA: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
    const DC_CHROMA: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
    const AC_LUMA: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d];
    const AC_CHROMA: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77];
    const AC_LUMA_VALUES: [u8; 162] = [
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
        0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52,
        0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25,
        0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45,
        0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83,
        0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
        0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6,
        0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3,
        0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8,
        0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ];
    const AC_CHROMA_VALUES: [u8; 162] = [
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
        0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33,
        0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18,
        0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44,
        0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63,
        0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a,
        0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97,
        0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4,
        0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca,
        0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7,
        0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ];
    let dc_values: Vec<u8> = (0..12).collect();
    // (class and table id, code counts by length, values)
    let tables: [(u8, &[u8; 16], &[u8]); 4] = [
        (0x00, &DC_LUMA, &dc_values),
        (0x10, &AC_LUMA, &AC_LUMA_VALUES),
        (0x01, &DC_CHROMA, &dc_values),
        (0x11, &AC_CHROMA, &AC_CHROMA_VALUES),
    ];
    let body: Vec<u8> = tables
        .iter()
        .flat_map(|(id, counts, values)| {
            std::iter::once(*id)
                .chain(counts.iter().copied())
                .chain(values.iter().copied())
        })
        .collect();
    let length = (body.len() + 2) as u16;
    let mut segment = vec![0xFF, 0xC4];
    segment.extend_from_slice(&length.to_be_bytes());
    segment.extend(body);
    segment
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_yuyv_is_grey_and_red_is_red() {
        // Two pixels of mid grey, then two of red (BT.601: Y 81, U 90, V 240).
        let yuyv = [126, 128, 126, 128, 81, 90, 81, 240];
        let rgb = yuyv_to_rgb(&yuyv, 4, 1).unwrap();
        assert!(
            rgb[..6].iter().all(|&c| (c as i32 - 128).abs() <= 1),
            "{rgb:?}"
        );
        assert!(rgb[6] > 250 && rgb[7] < 5 && rgb[8] < 5, "{rgb:?}");
        assert!(yuyv_to_rgb(&yuyv, 3, 1).is_none());
    }

    #[test]
    fn nv12_matches_yuyv_for_the_same_picture() {
        // 2 x 2 red: four Y values, then one U V pair.
        let nv12 = [81, 81, 81, 81, 90, 240];
        let rgb = nv12_to_rgb(&nv12, 2, 2).unwrap();
        let yuyv = yuyv_to_rgb(&[81, 90, 81, 240], 2, 1).unwrap();
        assert_eq!(&rgb[..6], &yuyv[..]);
        assert_eq!(&rgb[6..], &yuyv[..]);
        assert!(nv12_to_rgb(&nv12[..5], 2, 2).is_none());
    }

    /// A JPEG as a webcam sends it: the same picture with its Huffman
    /// tables taken out decodes the same once they're put back.
    #[test]
    fn a_motion_jpeg_without_its_tables_decodes_with_the_standard_ones() {
        let picture = image::RgbImage::from_fn(64, 48, |x, y| {
            image::Rgb([(x * 4) as u8, (y * 5) as u8, ((x + y) * 2) as u8])
        });
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode_image(&picture)
            .unwrap();
        assert!(has_huffman_tables(&jpeg));
        // Take every DHT segment out.
        let mut bare = jpeg[..2].to_vec();
        let mut at = 2;
        while at < jpeg.len() {
            let marker = jpeg[at + 1];
            if marker == 0xDA {
                bare.extend_from_slice(&jpeg[at..]);
                break;
            }
            let length = usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
            if marker != 0xC4 {
                bare.extend_from_slice(&jpeg[at..at + 2 + length]);
            }
            at += 2 + length;
        }
        assert!(!has_huffman_tables(&bare));
        let (w, h, rgb) = mjpeg_to_rgb(&bare).expect("decodes with the standard tables");
        let (_, _, want) = mjpeg_to_rgb(&jpeg).unwrap();
        assert_eq!((w, h), (64, 48));
        assert_eq!(rgb, want);
    }
}
