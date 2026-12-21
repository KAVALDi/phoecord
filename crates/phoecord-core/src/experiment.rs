//! Opt-in release identity. Never accept a runtime override from the parent process.
pub const ID: Option<&str> = option_env!("PHOECORD_BUILD_ID");

pub fn version() -> &'static str {
    static VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    VERSION.get_or_init(|| identity(env!("CARGO_PKG_VERSION"), ID))
}

fn identity(base: &str, id: Option<&str>) -> String {
    match id {
        Some(id) => format!("{base}+{id}"),
        None => base.to_owned(),
    }
}

/// Not an authentication mechanism. A port collision still requires an exact identity match.
pub fn listen(id: &str) -> String {
    let hash = id
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
    format!("127.0.0.1:{}", 20000 + hash % 28000)
}

pub fn compatible(peer: &str) -> bool {
    accepts(ID, version(), peer)
}

fn accepts(id: Option<&str>, local: &str, peer: &str) -> bool {
    id.is_none() || local == peer
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn experimental_reuse_requires_the_entire_identity() {
        let id = Some("translate-rc4-b2-abc");
        let v = identity("1.4.0", id);
        assert!(accepts(id, &v, &v));
        for other in [
            "1.4.0",
            "1.4.3",
            "1.4.0+tabs-abc",
            "1.4.0+translate-rc4-b2-def",
        ] {
            assert!(!accepts(id, &v, other));
        }
        assert!(accepts(None, "1.4.0", "1.4.3"));
        assert_ne!(listen("translate"), listen("tabs"));
        assert_ne!(listen("translate"), "127.0.0.1:18463");
    }
}
