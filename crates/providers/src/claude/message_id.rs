use std::hash::{BuildHasher, RandomState};

pub fn random() -> String {
    let [high, low] = [random_bits(), random_bits()];
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        high >> 32,
        (high >> 16) & 0xffff,
        high & 0xfff,
        0x8000 | ((low >> 48) & 0x3fff),
        low & 0xffff_ffff_ffff
    )
}

fn random_bits() -> u64 {
    RandomState::new().hash_one(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, thread};

    #[test]
    fn ids_look_like_uuids() {
        let id = random();
        let lengths: Vec<usize> = id.split('-').map(str::len).collect();
        assert_eq!(lengths, [8, 4, 4, 4, 12], "{id}");
        assert!(
            id.chars().all(|it| it == '-' || it.is_ascii_hexdigit()),
            "{id}"
        );
    }

    #[test]
    fn ids_never_repeat() {
        let threads: Vec<_> = (0..4)
            .map(|number| {
                thread::Builder::new()
                    .name(format!("message-ids-{number}"))
                    .spawn(|| (0..1000).map(|_| random()).collect::<Vec<_>>())
                    .expect("the thread starts")
            })
            .collect();
        let ids: HashSet<String> = threads
            .into_iter()
            .flat_map(|thread| thread.join().expect("the thread finishes"))
            .collect();
        assert_eq!(ids.len(), 4000);
    }
}
