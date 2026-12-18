//! Loopback values name the machine itself, never a deployment, so code may write them.

/// `localhost`, `*.localhost`, `127.x.x.x` or `::1`, with or without a scheme, port or path.
pub fn is_loopback(value: &str) -> bool {
    let rest = value.split_once("://").map_or(value, |(_, r)| r);
    let rest = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match rest.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None if rest.matches(':').count() > 1 => rest,
        None => rest.split(':').next().unwrap_or_default(),
    }
    .to_ascii_lowercase();
    host == "localhost"
        || host.ends_with(".localhost")
        || host == "::1"
        || host.strip_prefix("127.").is_some_and(|r| {
            r.split('.').count() == 3 && r.split('.').all(|o| o.parse::<u8>().is_ok())
        })
}

#[cfg(test)]
mod tests {
    use super::is_loopback;

    #[test]
    fn loopback_hosts_in_any_dress() {
        for v in [
            "localhost",
            "localhost:12349",
            "https://127.0.0.1:12345",
            "127.0.0.1:3478",
            "[::1]:80",
            "::1",
            "app.localhost",
            "http://LOCALHOST/x",
        ] {
            assert!(is_loopback(v), "{v}");
        }
        for v in [
            "work.avarok.net",
            "localhost.example.com",
            "127.0.0.1.nip.io",
            "1270.0.0.1",
            "stun.cloudflare.com:3478",
            "",
            "wss://local.avarok.net:12345",
        ] {
            assert!(!is_loopback(v), "{v}");
        }
    }
}
