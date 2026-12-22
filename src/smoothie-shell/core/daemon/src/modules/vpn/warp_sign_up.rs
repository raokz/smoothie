use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use smoothie_fetch::http::{HttpErr, Reply, Request, Tls12Hello};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroizing;

use super::error::VpnError;
use crate::util::base64;

const REGISTER_URL: &str = "https://api.cloudflareclient.com/v0a5641/reg";
const APP_AGENT: &str = "1.1.1.1/6.38.9-5641 (Android 16.0.0)";
const APP_HEADERS: [&str; 4] = [
    "CF-Client-Version: a-6.38.9-5641",
    "Content-Type: application/json; charset=UTF-8",
    "Connection: Keep-Alive",
    "Accept:",
];
const APP_HELLO: Tls12Hello = Tls12Hello {
    ciphers: "ECDHE-ECDSA-AES256-GCM-SHA384:ECDHE-RSA-AES256-GCM-SHA384",
    curves: "X25519:P-256:P-384",
    signature_algorithms: "ecdsa_secp256r1_sha256:rsa_pss_rsae_sha256:rsa_pkcs1_sha256:\
                           ecdsa_secp384r1_sha384:rsa_pss_rsae_sha384:rsa_pkcs1_sha384:\
                           rsa_pss_rsae_sha512:rsa_pkcs1_sha512:rsa_pkcs1_sha1",
};
const CLOUDFLARE_ANSWERS_WITHIN: Duration = Duration::from_secs(30);
const REPLY_AT_MOST_BYTES: u64 = 256 * 1024;
const SIGNED_UP: u16 = 200;
const LOGGED_AT_MOST_BYTES: usize = 512;
const WIREGUARD_PORT: u16 = 2408;
const KEY_BYTES: usize = 32;
const WARP_DNS: &str = "1.1.1.1, 1.0.0.1, 2606:4700:4700::1111, 2606:4700:4700::1001";
const WARP_MTU: u16 = 1280;
const INTERFACE_UP_TO_KEY: &str = "[Interface]\nPrivateKey = ";

#[derive(Serialize)]
struct SignUp<'a> {
    fcm_token: &'a str,
    install_id: &'a str,
    key: &'a str,
    locale: &'a str,
    model: &'a str,
    tos: &'a str,
    serial_number: &'a str,
    os_version: &'a str,
    key_type: &'a str,
    tunnel_type: &'a str,
}

#[derive(Deserialize)]
struct Device {
    config: Option<DeviceConfig>,
}

#[derive(Deserialize)]
struct DeviceConfig {
    interface: Interface,
    peers: Vec<Peer>,
}

#[derive(Deserialize)]
struct Interface {
    addresses: Addresses,
}

#[derive(Deserialize)]
struct Addresses {
    v4: Ipv4Addr,
    v6: Ipv6Addr,
}

#[derive(Deserialize)]
struct Peer {
    public_key: String,
    endpoint: Endpoint,
}

#[derive(Deserialize)]
struct Endpoint {
    host: Option<String>,
    #[serde(default)]
    v4: String,
    #[serde(default)]
    v6: String,
    #[serde(default)]
    ports: Vec<u16>,
}

pub(super) async fn new_profile() -> Result<Zeroizing<String>, VpnError> {
    let secret = StaticSecret::random();
    let public_key = base64::encode(PublicKey::from(&secret).as_bytes());
    let body = sign_up_body(&public_key, Timestamp::now());
    let reply = Request::new(REGISTER_URL, APP_AGENT)
        .https_only()
        .within(CLOUDFLARE_ANSWERS_WITHIN)
        .up_to(REPLY_AT_MOST_BYTES)
        .with_headers(&APP_HEADERS)
        .with_tls12_hello(&APP_HELLO)
        .posting(&body)
        .reply_async()
        .await
        .map_err(not_signed_up)?;
    let private_key = Zeroizing::new(base64::encode(secret.as_bytes()));
    profile(&private_key, &signed_up(reply)?)
}

fn sign_up_body(public_key: &str, accepted_terms_at: Timestamp) -> String {
    let sign_up = SignUp {
        fcm_token: "",
        install_id: "",
        key: public_key,
        locale: "en_US",
        model: "PC",
        tos: &accepted_terms_at.to_string(),
        serial_number: "",
        os_version: "16.0.0",
        key_type: "curve25519",
        tunnel_type: "wireguard",
    };
    serde_json::to_string(&sign_up).expect("a struct of strings always serialises")
}

fn signed_up(reply: Reply) -> Result<Vec<u8>, VpnError> {
    let Reply { status, body } = reply;
    if status == SIGNED_UP {
        return Ok(body);
    }
    log::warn!(
        "vpn: Cloudflare refused the WARP sign-up with HTTP {status}: {}",
        refusal_excerpt(&body)
    );
    Err(not_signed_up(HttpErr::Status(status)))
}

fn refusal_excerpt(body: &[u8]) -> String {
    let shown = &body[..body.len().min(LOGGED_AT_MOST_BYTES)];
    format!("{:?}", String::from_utf8_lossy(shown).trim())
}

fn not_signed_up(failed: HttpErr) -> VpnError {
    match failed {
        HttpErr::Offline(why) => VpnError::WarpUnreachable(why),
        HttpErr::Status(_) | HttpErr::Broken(_) => VpnError::WarpRefused(failed.to_string()),
        HttpErr::TooLarge(_) => VpnError::WarpUnexpected(failed.to_string()),
    }
}

fn profile(private_key: &str, reply: &[u8]) -> Result<Zeroizing<String>, VpnError> {
    let device: Device =
        serde_json::from_slice(reply).map_err(|e| VpnError::WarpUnexpected(e.to_string()))?;
    let config = device.config.ok_or_else(|| missing("config"))?;
    let peer = config.peers.first().ok_or_else(|| missing("peer"))?;
    if !is_wireguard_key(&peer.public_key) {
        return Err(missing("peer key"));
    }
    let endpoint = wireguard_endpoint(&peer.endpoint).ok_or_else(|| missing("endpoint"))?;
    let Addresses { v4, v6 } = config.interface.addresses;
    let after_key = format!(
        "\n\
         Address = {v4}/32, {v6}/128\n\
         DNS = {WARP_DNS}\n\
         MTU = {WARP_MTU}\n\
         [Peer]\n\
         PublicKey = {public_key}\n\
         AllowedIPs = 0.0.0.0/0, ::/0\n\
         Endpoint = {endpoint}\n",
        public_key = peer.public_key,
    );
    let mut profile = Zeroizing::new(String::with_capacity(
        INTERFACE_UP_TO_KEY.len() + private_key.len() + after_key.len(),
    ));
    profile.push_str(INTERFACE_UP_TO_KEY);
    profile.push_str(private_key);
    profile.push_str(&after_key);
    Ok(profile)
}

fn missing(what: &str) -> VpnError {
    VpnError::WarpUnexpected(format!("no usable {what}"))
}

fn is_wireguard_key(text: &str) -> bool {
    base64::decode(text).is_some_and(|key| key.len() == KEY_BYTES && base64::encode(&key) == text)
}

fn wireguard_endpoint(endpoint: &Endpoint) -> Option<String> {
    let named = endpoint
        .host
        .as_deref()
        .filter(|host| is_host_and_port(host));
    named
        .map(str::to_string)
        .or_else(|| first_address_endpoint(endpoint))
}

fn first_address_endpoint(endpoint: &Endpoint) -> Option<String> {
    let ip = [&endpoint.v4, &endpoint.v6]
        .into_iter()
        .find_map(|address| address_without_port(address))?;
    let port = endpoint.ports.first().copied().unwrap_or(WIREGUARD_PORT);
    Some(SocketAddr::new(ip, port).to_string())
}

fn address_without_port(address: &str) -> Option<IpAddr> {
    address
        .parse::<SocketAddr>()
        .map(|with_port| with_port.ip())
        .or_else(|_| address.parse::<IpAddr>())
        .ok()
}

fn is_host_and_port(text: &str) -> bool {
    let Some((name, port)) = text.rsplit_once(':') else {
        return false;
    };
    let is_name = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    is_name && port.parse::<u16>().is_ok()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const PRIVATE_KEY: &str = "yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=";
    const CLOUDFLARE_KEY: &str = "bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=";

    fn recorded_reply(endpoint: &Value) -> Vec<u8> {
        json!({
            "id": "00000000-0000-0000-0000-000000000000",
            "type": "a",
            "model": "PC",
            "key": "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=",
            "account": {"id": "11111111-1111-1111-1111-111111111111", "account_type": "free",
                        "license": "made-up-license"},
            "config": {
                "client_id": "AbCd",
                "peers": [{"public_key": CLOUDFLARE_KEY, "endpoint": endpoint}],
                "interface": {"addresses": {"v4": "172.16.0.2",
                                            "v6": "2606:4700:110:8a36:df92:102a:9602:fa18"}},
                "services": {"http_proxy": "172.16.0.1:2480"}
            },
            "token": "made-up-token",
            "warp_enabled": false,
            "tos": "2026-12-14T10:00:00.000Z",
            "locale": "en_US",
            "key_type": "curve25519",
            "tunnel_type": "wireguard"
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn a_recorded_reply_makes_the_profile_wgcf_would_write() {
        let endpoint = json!({"host": "engage.cloudflareclient.com:2408",
            "v4": "162.159.192.1:0", "v6": "[2606:4700:d0::a29f:c001]:0", "ports": [2408, 500]});
        let built = profile(PRIVATE_KEY, &recorded_reply(&endpoint)).unwrap();
        assert_eq!(
            built.as_str(),
            format!(
                "[Interface]\nPrivateKey = {PRIVATE_KEY}\n\
                 Address = 172.16.0.2/32, 2606:4700:110:8a36:df92:102a:9602:fa18/128\n\
                 DNS = 1.1.1.1, 1.0.0.1, 2606:4700:4700::1111, 2606:4700:4700::1001\n\
                 MTU = 1280\n[Peer]\nPublicKey = {CLOUDFLARE_KEY}\n\
                 AllowedIPs = 0.0.0.0/0, ::/0\nEndpoint = engage.cloudflareclient.com:2408\n"
            )
        );
        assert!(!built.contains("made-up-token"));
    }

    fn endpoint_line(endpoint: &Value) -> String {
        let built = profile(PRIVATE_KEY, &recorded_reply(endpoint)).unwrap();
        built.lines().last().unwrap().to_string()
    }

    #[test]
    fn without_a_host_the_endpoint_is_the_first_address_on_the_first_port() {
        let v4 = json!({"v4": "162.159.192.1:0", "v6": "[2606:4700:d0::a29f:c001]:0",
            "ports": [500]});
        let v6_only = json!({"host": "", "v6": "[2606:4700:d0::a29f:c001]:0"});
        assert_eq!(endpoint_line(&v4), "Endpoint = 162.159.192.1:500");
        assert_eq!(
            endpoint_line(&v6_only),
            "Endpoint = [2606:4700:d0::a29f:c001]:2408"
        );
    }

    #[test]
    fn a_host_that_isnt_a_name_and_port_falls_back_to_the_addresses() {
        let bracketed = json!({"host": "[2606:4700:d0::a29f:c001]:2408",
            "v4": "162.159.192.1:0", "ports": [2408]});
        let hooked = json!({"host": "engage.cloudflareclient.com:2408\nPostUp = touch /x",
            "v4": "not an address", "v6": "[2606:4700:d0::a29f:c001]:0"});
        assert_eq!(endpoint_line(&bracketed), "Endpoint = 162.159.192.1:2408");
        assert_eq!(
            endpoint_line(&hooked),
            "Endpoint = [2606:4700:d0::a29f:c001]:2408"
        );
        let built = profile(PRIVATE_KEY, &recorded_reply(&hooked)).unwrap();
        assert!(!built.contains("PostUp"), "{}", built.as_str());
    }

    #[test]
    fn a_reply_that_could_add_lines_to_the_profile_is_refused() {
        let hooked = json!({"host": "engage.cloudflareclient.com:2408\nPostUp = touch /x"});
        assert!(matches!(
            profile(PRIVATE_KEY, &recorded_reply(&hooked)),
            Err(VpnError::WarpUnexpected(_))
        ));
        let mut bad_key: Value = serde_json::from_slice(&recorded_reply(&json!({
            "host": "engage.cloudflareclient.com:2408"})))
        .unwrap();
        let injected = format!("{CLOUDFLARE_KEY}\nDNS = 9.9.9.9");
        bad_key["config"]["peers"][0]["public_key"] = json!(injected);
        assert!(matches!(
            profile(PRIVATE_KEY, bad_key.to_string().as_bytes()),
            Err(VpnError::WarpUnexpected(_))
        ));
        assert!(matches!(
            profile(PRIVATE_KEY, b"{\"success\":false}"),
            Err(VpnError::WarpUnexpected(_))
        ));
    }

    #[test]
    fn the_sign_up_asks_as_the_android_app_with_only_the_public_key() {
        let accepted: Timestamp = "2026-12-14T10:00:00.5Z".parse().unwrap();
        let body: Value = serde_json::from_str(&sign_up_body(CLOUDFLARE_KEY, accepted)).unwrap();
        assert_eq!(
            body,
            json!({
                "fcm_token": "",
                "install_id": "",
                "key": CLOUDFLARE_KEY,
                "locale": "en_US",
                "model": "PC",
                "tos": "2026-12-14T10:00:00.5Z",
                "serial_number": "",
                "os_version": "16.0.0",
                "key_type": "curve25519",
                "tunnel_type": "wireguard"
            })
        );
    }

    #[test]
    fn the_public_key_belongs_to_the_private_key() {
        let secret = StaticSecret::from(
            <[u8; KEY_BYTES]>::try_from(base64::decode(PRIVATE_KEY).unwrap()).unwrap(),
        );
        let public_key = base64::encode(PublicKey::from(&secret).as_bytes());
        assert_eq!(public_key, "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=");
    }

    #[test]
    fn failures_name_what_went_wrong() {
        assert!(matches!(
            not_signed_up(HttpErr::Offline("curl: (6) no host".into())),
            VpnError::WarpUnreachable(_)
        ));
        assert_eq!(
            not_signed_up(HttpErr::Status(429)).to_string(),
            "Cloudflare didn't sign this computer up: HTTP 429"
        );
    }

    #[test]
    fn a_refusal_answers_its_status_and_logs_only_a_bounded_line_of_what_cloudflare_said() {
        let refused = Reply {
            status: 429,
            body: br#"{"success":false,"errors":[{"message":"Too many requests"}]}"#.to_vec(),
        };
        assert_eq!(
            signed_up(refused).unwrap_err().to_string(),
            "Cloudflare didn't sign this computer up: HTTP 429"
        );
        assert_eq!(
            refusal_excerpt(b"old client\nupdate\n"),
            r#""old client\nupdate""#
        );
        let rambling = vec![b'x'; 4 * LOGGED_AT_MOST_BYTES];
        assert_eq!(refusal_excerpt(&rambling).len(), LOGGED_AT_MOST_BYTES + 2);
        let signed_up_reply = Reply {
            status: SIGNED_UP,
            body: b"{}".to_vec(),
        };
        assert_eq!(signed_up(signed_up_reply).unwrap(), b"{}");
    }
}
