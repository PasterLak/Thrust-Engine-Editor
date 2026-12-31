pub const SIDES: [u32; 6] = [256, 128, 64, 48, 32, 16];
const PICTURE: u16 = 3;
const GROUP: u16 = 14;
const NEUTRAL: u16 = 0x1010;

fn entry(out: &mut Vec<u8>, kind: u16, name: u16, language: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for number in [0xFFFF, kind, 0xFFFF, name] {
        out.extend(number.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    out.extend(if kind == 0 { 0u16 } else { NEUTRAL }.to_le_bytes());
    out.extend(language.to_le_bytes());
    out.extend([0; 8]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

pub fn resource(pictures: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    entry(&mut out, 0, 0, 0, &[]);
    for (index, (_, bytes)) in pictures.iter().enumerate() {
        entry(&mut out, PICTURE, index as u16 + 1, 1033, bytes);
    }
    entry(&mut out, GROUP, 1, 1033, &group(pictures));
    out
}

pub fn group(pictures: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut group = Vec::new();
    for number in [0, 1, pictures.len() as u16] {
        group.extend(number.to_le_bytes());
    }
    for (index, (side, bytes)) in pictures.iter().enumerate() {
        let name = index as u16 + 1;
        let side = (*side % 256) as u8;
        group.extend([side, side, 0, 0]);
        group.extend(1u16.to_le_bytes());
        group.extend(32u16.to_le_bytes());
        group.extend((bytes.len() as u32).to_le_bytes());
        group.extend(name.to_le_bytes());
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resource_file_has_all_pictures_and_a_group() {
        let bytes = resource(&[(256, vec![1; 5]), (16, vec![2; 8])]);
        assert_eq!(bytes[..8], [0, 0, 0, 0, 32, 0, 0, 0]);
        assert_eq!(bytes.len(), 32 + (32 + 8) + (32 + 8) + 32 + 36);
        let group = &bytes[bytes.len() - 36..];
        assert_eq!(group[..8], [0, 0, 1, 0, 2, 0, 0, 0]);
        assert_eq!(group[14], 5);
    }
}
