//! The client side of Throne's remote API (spec/protocol.md of throneproj/Throne-api), without the
//! socket.
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::ChaCha20Poly1305;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

pub const KEY_LEN: usize = 32;
/// The bytes each side opens with: the server sends this many, the client a version byte more.
pub const RANDOM_LEN: usize = 16;
const TAG_LEN: usize = 16;
/// Far above any status, so that a wrong peer cannot make us allocate much.
const MAX_FRAME: usize = 1 << 20;
pub const STATUS_REQUEST: &str = r#"{"method":"GET","path":"/v1/status"}"#;

/// The key as Throne shows it: base64url without padding.
pub fn decode_key(text: &str) -> Option<[u8; KEY_LEN]> {
    let text = text.trim();
    if text.len() != 43 {
        return None;
    }
    let mut key = [0; KEY_LEN];
    let (mut bits, mut have, mut at) = (0u32, 0, 0);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        have += 6;
        if have >= 8 {
            have -= 8;
            *key.get_mut(at)? = (bits >> have) as u8;
            at += 1;
        }
    }
    (at == KEY_LEN).then_some(key)
}

/// One connection's direction keys and frame counters.
pub struct Session {
    send: [u8; 32],
    receive: [u8; 32],
    sent: u64,
    received: u64,
}

fn derive(key: &[u8; KEY_LEN], label: &[u8], server: &[u8], client: &[u8]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC takes any key length");
    mac.update(label);
    mac.update(server);
    mac.update(client);
    mac.finalize().into_bytes().into()
}

fn nonce(counter: u64) -> [u8; 12] {
    let mut nonce = [0; 12];
    nonce[4..].copy_from_slice(&counter.to_be_bytes());
    nonce
}

impl Session {
    /// The session and the hello to send back to a server that sent `server`.
    pub fn new(
        key: &[u8; KEY_LEN],
        server: &[u8; RANDOM_LEN],
        client: &[u8; RANDOM_LEN],
    ) -> (Session, [u8; RANDOM_LEN + 1]) {
        let mut hello = [1; RANDOM_LEN + 1];
        hello[1..].copy_from_slice(client);
        let session = Session {
            send: derive(key, b"throne-api/1 c2s", server, client),
            receive: derive(key, b"throne-api/1 s2c", server, client),
            sent: 0,
            received: 0,
        };
        (session, hello)
    }

    /// A whole frame: the length header, then ciphertext and tag.
    pub fn seal(&mut self, plain: &[u8]) -> Option<Vec<u8>> {
        let header = u32::try_from(plain.len() + TAG_LEN).ok()?.to_be_bytes();
        let payload = Payload {
            msg: plain,
            aad: &header,
        };
        let sealed = ChaCha20Poly1305::new(&self.send.into())
            .encrypt(&nonce(self.sent).into(), payload)
            .ok()?;
        self.sent += 1;
        Some([header.as_slice(), &sealed].concat())
    }

    /// The length of the body that follows `header`; none when it is not a plausible frame.
    pub fn body_len(header: [u8; 4]) -> Option<usize> {
        let len = u32::from_be_bytes(header) as usize;
        (TAG_LEN..=MAX_FRAME).contains(&len).then_some(len)
    }

    /// The plaintext of a frame; none when it does not authenticate.
    pub fn open(&mut self, header: [u8; 4], body: &[u8]) -> Option<Vec<u8>> {
        let payload = Payload {
            msg: body,
            aad: &header,
        };
        let plain = ChaCha20Poly1305::new(&self.receive.into())
            .decrypt(&nonce(self.received).into(), payload)
            .ok()?;
        self.received += 1;
        Some(plain)
    }
}

/// What the VPN widget takes from `GET /v1/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// `idle`, `connecting`, `running` or `stopping`.
    pub state: String,
    pub profile: Option<String>,
    pub tun: bool,
    pub system_proxy: bool,
    pub profile_type: Option<String>,
    /// The id of the routing profile in use.
    pub route: Option<i64>,
    /// What that routing profile says, when it could be read.
    pub routing: Option<Routing>,
}

/// The outbound number of the running profile.
pub const PROXY: i64 = -1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Routing {
    /// `rules`, `raw` or `remote`.
    pub kind: String,
    /// Where traffic no rule matches goes; none for a raw configuration, which says it itself.
    pub default_outbound: Option<i64>,
    /// The ids of the VPN profiles that run alongside, and their names once asked.
    pub endpoints: Vec<i64>,
    pub endpoint_names: Vec<String>,
}

pub fn route_request(id: i64) -> String {
    format!(r#"{{"method":"GET","path":"/v1/routes/{id}"}}"#)
}

pub fn parse_route(response: &[u8]) -> Option<Routing> {
    let response: Value = serde_json::from_slice(response).ok()?;
    if response.get("status")?.as_u64()? != 200 {
        return None;
    }
    let body = response.get("body")?;
    let kind = body.get("kind").and_then(Value::as_str).unwrap_or("rules");
    Some(Routing {
        kind: kind.to_string(),
        default_outbound: body
            .get("default_outbound")
            .and_then(Value::as_i64)
            .filter(|_| kind != "raw"),
        endpoints: body
            .get("endpoints")
            .and_then(Value::as_array)
            .map(|ids| ids.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default(),
        endpoint_names: Vec::new(),
    })
}

pub fn parse_status(response: &[u8]) -> Option<Status> {
    let response: Value = serde_json::from_slice(response).ok()?;
    if response.get("status")?.as_u64()? != 200 {
        return None;
    }
    let body = response.get("body")?;
    let flag = |name: &str| body.get(name).and_then(Value::as_bool).unwrap_or(false);
    Some(Status {
        state: body.get("state")?.as_str()?.to_string(),
        profile: body
            .get("profile")
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string),
        tun: flag("tun"),
        system_proxy: flag("system_proxy"),
        profile_type: body
            .get("profile")
            .and_then(|p| p.get("type"))
            .and_then(Value::as_str)
            .map(str::to_string),
        route: body
            .get("route")
            .and_then(|r| r.get("id"))
            .and_then(Value::as_i64),
        routing: None,
    })
}

pub fn profile_request(id: i64) -> String {
    format!(r#"{{"method":"GET","path":"/v1/profiles/{id}"}}"#)
}

pub fn parse_profile_name(response: &[u8]) -> Option<String> {
    let response: Value = serde_json::from_slice(response).ok()?;
    if response.get("status")?.as_u64()? != 200 {
        return None;
    }
    let name = response.get("body")?.get("name")?.as_str()?;
    Some(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    // The first case of spec/vectors/v1.json.
    #[test]
    fn frames_match_the_published_vectors() {
        let key = decode_key("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8").unwrap();
        assert_eq!(key.to_vec(), (0..32).collect::<Vec<u8>>());
        let server = hex("a0a1a2a3a4a5a6a7a8a9aaabacadaeaf").try_into().unwrap();
        let client = hex("b0b1b2b3b4b5b6b7b8b9babbbcbdbebf").try_into().unwrap();
        let (mut session, hello) = Session::new(&key, &server, &client);
        assert_eq!(hello.to_vec(), hex("01b0b1b2b3b4b5b6b7b8b9babbbcbdbebf"));
        assert_eq!(
            session.seal(STATUS_REQUEST.as_bytes()).unwrap(),
            hex("00000034bbaf22ae010f5f76f0a362090bdd23f882878666caec9cd0dd49fa42b579bf7070c1841466f2f617e15f81c8e40a70d369495f69")
        );
        let answer = hex("00000036605e3560e63dce5a2254de4d8159a763839d7cf60a4fd8830218ecf1a081cd234f0aa613545c0da4a7f683b7cedc39d2d3674c6d4801");
        let header: [u8; 4] = answer[..4].try_into().unwrap();
        assert_eq!(Session::body_len(header), Some(answer.len() - 4));
        let plain = session.open(header, &answer[4..]).unwrap();
        assert_eq!(plain, br#"{"status":200,"body":{"state":"idle"}}"#);
    }

    #[test]
    fn a_tampered_frame_and_a_bad_key_are_refused() {
        assert_eq!(decode_key("short"), None);
        assert_eq!(decode_key(&"=".repeat(43)), None);
        let key = [7; KEY_LEN];
        let (mut session, _) = Session::new(&key, &[1; RANDOM_LEN], &[2; RANDOM_LEN]);
        assert_eq!(session.open([0, 0, 0, 16], &[0; 16]), None);
        assert_eq!(Session::body_len([0, 0, 0, 15]), None);
    }

    #[test]
    fn the_default_outbound_is_read_from_the_routing_profile() {
        let routing = parse_route(
            br#"{"status":200,"body":{"kind":"rules","default_outbound":-2,"endpoints":[1]}}"#,
        )
        .unwrap();
        assert_eq!(routing.default_outbound, Some(-2));
        assert_eq!(routing.endpoints, [1]);
        let name = parse_profile_name(br#"{"status":200,"body":{"name":"lab"}}"#);
        assert_eq!(name.as_deref(), Some("lab"));
        let raw = parse_route(br#"{"status":200,"body":{"kind":"raw","default_outbound":-1}}"#);
        assert_eq!(raw.unwrap().default_outbound, None);
        assert_eq!(parse_route(br#"{"status":404}"#), None);
    }

    #[test]
    fn the_status_is_read_from_the_response() {
        let status = parse_status(
            br#"{"status":200,"body":{"state":"running","profile":{"id":1,"name":"de"},"tun":true}}"#,
        )
        .unwrap();
        assert_eq!(status.profile.as_deref(), Some("de"));
        assert!(status.tun && !status.system_proxy);
        assert_eq!(parse_status(br#"{"status":409}"#), None);
    }
}
