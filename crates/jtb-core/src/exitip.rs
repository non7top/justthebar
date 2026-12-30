//! The address the internet sees, as Cloudflare's trace page reports it.

pub const TRACE_HOST: &str = "www.cloudflare.com";
pub const TRACE_PATH: &str = "/cdn-cgi/trace";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exit {
    pub ip: String,
    /// Two letter country code in lower case.
    pub country: [u8; 2],
}

/// Reads the `key=value` lines of the trace page.
pub fn parse_trace(text: &str) -> Option<Exit> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .map(str::trim)
    };
    let ip: std::net::IpAddr = value("ip")?.parse().ok()?;
    let country: [u8; 2] = value("loc")?.as_bytes().try_into().ok()?;
    country.iter().all(u8::is_ascii_alphabetic).then(|| Exit {
        ip: ip.to_string(),
        country: country.map(|c| c.to_ascii_lowercase()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trace_page_gives_the_address_and_country() {
        let exit = parse_trace("fl=1\nip=192.0.2.7\nvisit_scheme=https\nloc=DE\n").unwrap();
        assert_eq!((exit.ip.as_str(), &exit.country), ("192.0.2.7", b"de"));
        assert_eq!(parse_trace("ip=nonsense\nloc=DE"), None);
        assert_eq!(parse_trace("ip=192.0.2.7\nloc=T1"), None);
    }
}
