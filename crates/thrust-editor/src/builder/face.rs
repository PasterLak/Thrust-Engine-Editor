const PICTURE: u32 = 3;
const GROUP: u32 = 14;
const LANGUAGE: u32 = 1033;
const FOLDER: u32 = 0x8000_0000;
const READ_DATA: u32 = 0x4000_0040;
const SECTION: usize = 40;
const RESOURCES: usize = 112 + 2 * 8;

struct Leaf {
    path: [u32; 3],
    place: u32,
    size: u32,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let own = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(own.try_into().ok()?))
}

fn half(bytes: &[u8], at: usize) -> Option<usize> {
    let own = bytes.get(at..at.checked_add(2)?)?;
    Some(usize::from(u16::from_le_bytes(own.try_into().ok()?)))
}

fn put(bytes: &mut [u8], at: usize, value: u32) -> Option<()> {
    bytes.get_mut(at..at + 4)?.copy_from_slice(&value.to_le_bytes());
    Some(())
}

fn entries(tree: &[u8], at: usize) -> Option<Vec<(u32, u32)>> {
    let count = half(tree, at + 12)? + half(tree, at + 14)?;
    let entry = |index: usize| {
        let at = at + 16 + index * 8;
        Some((word(tree, at)?, word(tree, at + 4)?))
    };
    (0..count).map(entry).collect()
}

fn leaves(tree: &[u8]) -> Option<Vec<Leaf>> {
    let mut found = Vec::new();
    let inner = |to: u32| (to & FOLDER != 0).then_some((to & !FOLDER) as usize);
    for (kind, names) in entries(tree, 0)? {
        for (name, languages) in entries(tree, inner(names)?)? {
            for (language, data) in entries(tree, inner(languages)?)? {
                let path = [kind, name, language];
                if path.iter().any(|own| own & FOLDER != 0) || data & FOLDER != 0 {
                    return None;
                }
                let (place, size) = (word(tree, data as usize)?, word(tree, data as usize + 4)?);
                found.push(Leaf { path, place, size });
            }
        }
    }
    Some(found)
}

fn branch(tree: &mut Vec<u8>, ids: &[u32]) -> usize {
    tree.extend([0; 12]);
    tree.extend(0u16.to_le_bytes());
    tree.extend((ids.len() as u16).to_le_bytes());
    let first = tree.len();
    for id in ids {
        tree.extend(id.to_le_bytes());
        tree.extend([0; 4]);
    }
    first
}

fn different(leaves: &[Leaf], level: usize) -> Vec<(u32, &[Leaf])> {
    let groups = leaves.chunk_by(|one, two| one.path[level] == two.path[level]);
    groups.map(|own| (own[0].path[level], own)).collect()
}

fn grow(tree: &mut Vec<u8>, leaves: &[Leaf], level: usize) -> Option<()> {
    let groups = different(leaves, level);
    let ids: Vec<_> = groups.iter().map(|(id, _)| *id).collect();
    let first = branch(tree, &ids);
    for (index, (_, own)) in groups.into_iter().enumerate() {
        let next = tree.len() as u32;
        if level < 2 {
            put(tree, first + index * 8 + 4, next | FOLDER)?;
            grow(tree, own, level + 1)?;
        } else {
            put(tree, first + index * 8 + 4, next)?;
            for number in [own[0].place, own[0].size, 0, 0] {
                tree.extend(number.to_le_bytes());
            }
        }
    }
    Some(())
}

pub fn wear(program: &[u8], pictures: &[(u32, Vec<u8>)]) -> Option<Vec<u8>> {
    let head = word(program, 0x3C)? as usize;
    if program.get(head..head + 4)? != b"PE\0\0" || half(program, head + 24)? != 0x20B {
        return None;
    }
    let (count, own) = (half(program, head + 6)?, head + 24);
    let table = own + half(program, head + 20)?;
    let [section_step, file_step] = [word(program, own + 32)?, word(program, own + 36)?];
    let next = table + count * SECTION;
    if next + SECTION > word(program, own + 60)? as usize || program[next..next + SECTION] != [0; SECTION] {
        return None;
    }
    let (mut place, mut leaves) = (0, Vec::new());
    let old = word(program, own + RESOURCES)?;
    for at in (0..count).map(|index| table + index * SECTION) {
        let (size, start) = (word(program, at + 8)?, word(program, at + 12)?);
        let (kept, from) = (word(program, at + 16)?, word(program, at + 20)? as usize);
        place = place.max((start + size.max(kept)).next_multiple_of(section_step));
        if old != 0 && (start..start + size).contains(&old) {
            let from = from + (old - start) as usize;
            let tree = program.get(from..from + word(program, own + RESOURCES + 4)? as usize)?;
            leaves = self::leaves(tree)?;
        }
    }
    leaves.retain(|leaf| ![PICTURE, GROUP].contains(&leaf.path[0]));
    let mut data = Vec::new();
    let mut add = |kind: u32, name: u32, bytes: &[u8]| {
        leaves.push(Leaf {
            path: [kind, name, LANGUAGE],
            place: data.len() as u32,
            size: bytes.len() as u32,
        });
        data.extend(bytes);
        data.resize(data.len().next_multiple_of(8), 0);
    };
    for (index, (_, bytes)) in pictures.iter().enumerate() {
        add(PICTURE, index as u32 + 1, bytes);
    }
    add(GROUP, 1, &super::badge::group(pictures));
    leaves.sort_by_key(|leaf| leaf.path);
    let mut tree = Vec::new();
    grow(&mut tree, &leaves, 0)?;
    let whole = tree.len().next_multiple_of(8);
    for leaf in &mut leaves {
        if [PICTURE, GROUP].contains(&leaf.path[0]) {
            leaf.place += place + whole as u32;
        }
    }
    tree.clear();
    grow(&mut tree, &leaves, 0)?;
    tree.resize(whole, 0);
    tree.append(&mut data);
    let size = tree.len() as u32;
    tree.resize(tree.len().next_multiple_of(file_step as usize), 0);
    let mut out = program.to_vec();
    out.resize(out.len().next_multiple_of(file_step as usize), 0);
    let from = out.len() as u32;
    out[next..next + 8].copy_from_slice(b".icon\0\0\0");
    let numbers = [size, place, tree.len() as u32, from];
    for (index, number) in numbers.into_iter().enumerate() {
        put(&mut out, next + 8 + index * 4, number)?;
    }
    put(&mut out, next + 36, READ_DATA)?;
    out[head + 6..head + 8].copy_from_slice(&(count as u16 + 1).to_le_bytes());
    let data_size = word(&out, own + 8)? + tree.len() as u32;
    put(&mut out, own + 8, data_size)?;
    put(&mut out, own + 56, (place + size).next_multiple_of(section_step))?;
    put(&mut out, own + 64, 0)?;
    put(&mut out, own + RESOURCES, place)?;
    put(&mut out, own + RESOURCES + 4, size)?;
    out.extend(tree);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(resources: bool) -> Vec<u8> {
        let mut out = vec![0; 1024];
        put(&mut out, 0x3C, 0x40).unwrap();
        out[0x40..0x44].copy_from_slice(b"PE\0\0");
        out[0x46] = 1;
        out[0x54] = 240;
        out[0x58..0x5A].copy_from_slice(&0x20Bu16.to_le_bytes());
        for (at, value) in [(32, 4096), (36, 512), (56, 8192), (60, 1024)] {
            put(&mut out, 0x58 + at, value).unwrap();
        }
        let table = 0x58 + 240;
        for (at, value) in [(8, 512), (12, 4096), (16, 512), (20, 1024)] {
            put(&mut out, table + at, value).unwrap();
        }
        let mut tree = Vec::new();
        let leaf = |path, place| Leaf { path, place, size: 3 };
        let old = [
            leaf([3, 1, 1033], 5000),
            leaf([14, 9, 1033], 5100),
            leaf([24, 1, 1033], 5200),
        ];
        grow(&mut tree, &old, 0).unwrap();
        if resources {
            put(&mut out, 0x58 + RESOURCES, 4096).unwrap();
            put(&mut out, 0x58 + RESOURCES + 4, tree.len() as u32).unwrap();
        }
        tree.resize(512, 7);
        out.extend(tree);
        out
    }

    #[test]
    fn a_program_gets_new_pictures_and_keeps_what_else_it_has() {
        for resources in [false, true] {
            let old = program(resources);
            let new = wear(&old, &[(256, vec![1; 700]), (16, vec![2; 9])]).unwrap();
            assert_eq!((new[0x46], new.len() % 512), (2, 0));
            let (place, size) = (
                word(&new, 0x58 + RESOURCES).unwrap(),
                word(&new, 0x58 + RESOURCES + 4).unwrap(),
            );
            assert_eq!(place, 8192);
            assert!(word(&new, 0x58 + 56).unwrap() >= place + size);
            let tree = &new[old.len()..];
            let found = leaves(tree).unwrap();
            let kinds: Vec<_> = found.iter().map(|leaf| leaf.path[..2].to_vec()).collect();
            let mut wanted = vec![vec![3, 1], vec![3, 2], vec![14, 1]];
            wanted.extend(resources.then(|| vec![24, 1]));
            assert_eq!(kinds, wanted);
            let bytes = |leaf: &Leaf| &tree[(leaf.place - place) as usize..][..leaf.size as usize];
            assert_eq!((bytes(&found[0]), bytes(&found[1])), (&[1; 700][..], &[2; 9][..]));
            assert_eq!(found.get(3).map(|leaf| leaf.place), resources.then_some(5200));
            assert!(wear(&new, &[(16, vec![3; 5])]).is_some());
        }
    }

    #[test]
    fn what_is_no_program_stays_as_it_is() {
        assert!(wear(b"text", &[]).is_none() && wear(&[0; 4096], &[]).is_none());
    }
}
