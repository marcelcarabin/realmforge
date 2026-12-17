//! `getrandom` for the browser build. Nothing in the game asks the OS for randomness (every
//! RNG is seeded), but `rand`'s defaults link it in; this keeps the link happy.

fn clock_random(buf: &mut [u8]) -> Result<(), getrandom::Error> {
    let mut x = (crate::vfs::unix_now() * 1e6) as u64 | 1;
    for b in buf {
        // xorshift64
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = x as u8;
    }
    Ok(())
}

getrandom::register_custom_getrandom!(clock_random);
