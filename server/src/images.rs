//! Recognises images by their content and removes location, camera and editing
//! data from them. The picture itself is copied, never re-encoded.

#[derive(Debug, PartialEq, Eq)]
pub enum Checked {
    /// An image, cleaned.
    Image { mime: &'static str, bytes: Vec<u8> },
    /// Not an image.
    Other,
    /// An image whose hidden data can't be removed here, or a damaged one.
    Refused,
}

pub fn check(input: &[u8]) -> Checked {
    let cleaned = if input.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("image/jpeg", clean_jpeg(input))
    } else if input.starts_with(PNG) {
        ("image/png", clean_png(input))
    } else if input.starts_with(b"RIFF") && input.get(8..12) == Some(b"WEBP") {
        ("image/webp", clean_webp(input))
    } else if input.starts_with(b"GIF87a") || input.starts_with(b"GIF89a") {
        ("image/gif", Some(input.to_vec()))
    } else if input.starts_with(b"II*\0") || input.starts_with(b"MM\0*") || is_heif(input) {
        return Checked::Refused;
    } else {
        return Checked::Other;
    };
    match cleaned {
        (mime, Some(bytes)) => Checked::Image { mime, bytes },
        (_, None) => Checked::Refused,
    }
}

/// HEIC and AVIF, the formats phone cameras save by default.
fn is_heif(input: &[u8]) -> bool {
    input.get(4..8) == Some(b"ftyp")
        && input.get(8..12).is_some_and(|brand| {
            [b"heic", b"heix", b"hevc", b"heim", b"heis", b"mif1", b"msf1", b"avif", b"avis"]
                .iter()
                .any(|b| *b == brand)
        })
}

fn clean_jpeg(input: &[u8]) -> Option<Vec<u8>> {
    const EXIF: &[u8] = b"Exif\0\0";
    let mut out = vec![0xFF, 0xD8];
    let mut at = 2;
    loop {
        // Padding may come before a marker.
        while input.get(at) == Some(&0xFF) && input.get(at + 1) == Some(&0xFF) {
            at += 1;
        }
        if *input.get(at)? != 0xFF {
            return None;
        }
        let marker = *input.get(at + 1)?;
        if marker == 0xD9 {
            break;
        }
        let length = usize::from(u16::from_be_bytes([*input.get(at + 2)?, *input.get(at + 3)?]));
        let data = input.get(at + 4..at + 2 + length)?;
        let keep = match marker {
            0xE0 | 0xEE => true,
            0xE2 => data.starts_with(b"ICC_PROFILE\0"),
            0xE1..=0xEF | 0xFE => false,
            _ => true,
        };
        if keep {
            out.extend_from_slice(&input[at..at + 2 + length]);
        } else if marker == 0xE1 && data.starts_with(EXIF) {
            // Without its orientation, a phone photo would appear sideways.
            if let Some(turn @ 2..=8) = orientation(&data[EXIF.len()..]) {
                out.extend_from_slice(&[0xFF, 0xE1, 0, 34]);
                out.extend_from_slice(EXIF);
                out.extend_from_slice(&[b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1]);
                out.extend_from_slice(&[0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, turn, 0, 0, 0, 0, 0, 0]);
            }
        }
        at += 2 + length;
        if marker == 0xDA {
            let start = at;
            // Picture data runs until a marker other than a restart. Some cameras leave out the end marker.
            while at < input.len()
                && !(input[at] == 0xFF && input.get(at + 1).is_some_and(|m| !matches!(m, 0 | 0xD0..=0xD7 | 0xFF)))
            {
                at += 1;
            }
            out.extend_from_slice(&input[start..at]);
            if at == input.len() {
                break;
            }
        }
    }
    // Anything after the end marker, such as a second photo with its own location, is dropped.
    out.extend_from_slice(&[0xFF, 0xD9]);
    Some(out)
}

fn orientation(tiff: &[u8]) -> Option<u8> {
    let big = match tiff.get(..4)? {
        b"MM\0*" => true,
        b"II*\0" => false,
        _ => return None,
    };
    let short = |at: usize| -> Option<u16> {
        let bytes = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if big { u16::from_be_bytes(bytes) } else { u16::from_le_bytes(bytes) })
    };
    let offset: [u8; 4] = tiff.get(4..8)?.try_into().ok()?;
    let table = usize::try_from(if big { u32::from_be_bytes(offset) } else { u32::from_le_bytes(offset) }).ok()?;
    let entries = usize::from(short(table)?);
    (0..entries).find_map(|i| {
        let entry = table.checked_add(2 + i * 12)?;
        (short(entry)? == 0x0112).then(|| short(entry + 8)).flatten().and_then(|value| u8::try_from(value).ok())
    })
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn clean_png(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = PNG.to_vec();
    let mut at = PNG.len();
    loop {
        let length = usize::try_from(u32::from_be_bytes(input.get(at..at + 4)?.try_into().ok()?)).ok()?;
        let kind: &[u8; 4] = input.get(at + 4..at + 8)?.try_into().ok()?;
        let chunk = input.get(at..at.checked_add(length)?.checked_add(12)?)?;
        // Chunks a decoder must understand start with a capital letter.
        let keep = kind[0].is_ascii_uppercase()
            || matches!(
                kind,
                b"tRNS"
                    | b"gAMA"
                    | b"cHRM"
                    | b"sRGB"
                    | b"iCCP"
                    | b"cICP"
                    | b"sBIT"
                    | b"bKGD"
                    | b"pHYs"
                    | b"acTL"
                    | b"fcTL"
                    | b"fdAT"
            );
        if keep {
            out.extend_from_slice(chunk);
        }
        if kind == b"IEND" {
            return Some(out);
        }
        at += chunk.len();
    }
}

fn clean_webp(input: &[u8]) -> Option<Vec<u8>> {
    const HAS_XMP_OR_EXIF: u8 = 0b0000_1100;
    let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
    let mut at = 12;
    while at < input.len() {
        let kind: &[u8; 4] = input.get(at..at + 4)?.try_into().ok()?;
        let length = usize::try_from(u32::from_le_bytes(input.get(at + 4..at + 8)?.try_into().ok()?)).ok()?;
        let end = at.checked_add(8)?.checked_add(length)?;
        let chunk = input.get(at..end)?;
        if matches!(kind, b"VP8 " | b"VP8L" | b"VP8X" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP") {
            let start = out.len();
            out.extend_from_slice(chunk);
            if kind == b"VP8X" {
                *out.get_mut(start + 8)? &= !HAS_XMP_OR_EXIF;
            }
            if length % 2 == 1 {
                out.push(0);
            }
        }
        at = end + length % 2;
    }
    let size = u32::try_from(out.len() - 8).ok()?;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"GPS 24.7136 N, 46.6753 E";

    fn holds_secret(bytes: &[u8]) -> bool {
        bytes.windows(SECRET.len()).any(|w| w == SECRET)
    }

    fn segment(marker: u8, data: &[u8]) -> Vec<u8> {
        let length = u16::try_from(data.len() + 2).unwrap().to_be_bytes();
        [&[0xFF, marker], length.as_slice(), data].concat()
    }

    fn cleaned(input: &[u8], expected: &str) -> Vec<u8> {
        match check(input) {
            Checked::Image { mime, bytes } if mime == expected => bytes,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn msg_10_jpeg_loses_location_but_keeps_its_orientation() {
        let tiff = [b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0", SECRET].concat();
        let picture = [1, 2, 0xFF, 0, 3, 0xFF, 0xD0, 4];
        let photo = [
            &[0xFF, 0xD8][..],
            &segment(0xE0, b"JFIF\0"),
            &segment(0xE1, &[b"Exif\0\0", tiff.as_slice()].concat()),
            &segment(0xE1, &[b"http://ns.adobe.com/xap/1.0/\0", SECRET].concat()),
            &segment(0xE2, b"ICC_PROFILE\0colours"),
            &segment(0xED, SECRET),
            &segment(0xFE, SECRET),
            &segment(0xDA, b"scan"),
            &picture,
            &segment(0xC4, b"table"),
            &segment(0xDA, b"scan"),
            &picture,
            &[0xFF, 0xD9],
            SECRET,
        ]
        .concat();
        let clean = cleaned(&photo, "image/jpeg");
        assert!(!holds_secret(&clean));
        assert_eq!(clean.windows(picture.len()).filter(|w| *w == picture).count(), 2, "the picture is untouched");
        assert!(clean.windows(11).any(|w| w == b"ICC_PROFILE"));
        let exif = clean.windows(6).position(|w| w == b"Exif\0\0").unwrap();
        assert_eq!(orientation(&clean[exif + 6..]), Some(6));
        assert_eq!(cleaned(&clean, "image/jpeg"), clean, "cleaning twice changes nothing");
    }

    #[test]
    fn msg_10_png_and_webp_lose_hidden_text() {
        let chunk = |kind: &[u8; 4], data: &[u8]| {
            [&u32::try_from(data.len()).unwrap().to_be_bytes()[..], kind, data, &[0; 4]].concat()
        };
        let png = [
            PNG,
            &chunk(b"IHDR", b"size"),
            &chunk(b"eXIf", SECRET),
            &chunk(b"iTXt", SECRET),
            &chunk(b"IDAT", b"picture"),
            &chunk(b"IEND", b""),
            SECRET,
        ]
        .concat();
        let clean = cleaned(&png, "image/png");
        assert!(!holds_secret(&clean) && clean.windows(7).any(|w| w == b"picture"));

        let chunk = |kind: &[u8; 4], data: &[u8]| {
            let padding = &[0][..data.len() % 2];
            [kind, &u32::try_from(data.len()).unwrap().to_le_bytes()[..], data, padding].concat()
        };
        let webp = [
            b"RIFF\0\0\0\0WEBP",
            &chunk(b"VP8X", &[0b0001_1100, 0, 0, 0, 1, 0, 0, 1, 0, 0])[..],
            &chunk(b"VP8L", b"picture"),
            &chunk(b"EXIF", SECRET),
            &chunk(b"XMP ", SECRET),
        ]
        .concat();
        let clean = cleaned(&webp, "image/webp");
        assert!(!holds_secret(&clean) && clean.windows(7).any(|w| w == b"picture"));
        assert_eq!(clean[20], 0b0001_0000, "only the transparency flag is left");
        assert_eq!(u32::from_le_bytes(clean[4..8].try_into().unwrap()) as usize, clean.len() - 8);
    }

    #[test]
    fn damaged_and_unsupported_images_are_refused_without_a_crash() {
        assert_eq!(check(b"\0\0\0\x18ftypheic\0\0\0\0"), Checked::Refused);
        assert_eq!(check(b"II*\0\x08\0\0\0"), Checked::Refused);
        assert_eq!(check(b"just some words"), Checked::Other);
        for start in [&[0xFF, 0xD8, 0xFF][..], PNG, b"RIFF\0\0\0\0WEBPVP8X"] {
            for tail in [&[][..], &[0xFF; 9], &[0; 9], &[0xE1, 0xFF, 0xFF, 1]] {
                // Any answer is fine, as long as there is one.
                let _ = check(&[start, tail].concat());
            }
        }
        assert_eq!(check(&[PNG, &[0xFF; 40]].concat()), Checked::Refused);
    }
}
