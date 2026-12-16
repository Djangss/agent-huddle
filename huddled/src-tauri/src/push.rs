//! Web Push to the PWA (#128): one notification per new need, while no web page is on screen.
//! The VAPID key and the subscriptions live in the state dir (`push.json`, mode 600); curl delivers, like notify-send shows.
use super::*;
use base64ct::{Base64UrlUnpadded as B64, Encoding};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::os::unix::fs::OpenOptionsExt;
use std::sync::{atomic::{AtomicU64, AtomicUsize}, LazyLock};
use web_push_native::{jwt_simple::algorithms::{ECDSAP256PublicKeyLike, ES256KeyPair}, WebPushBuilder};

/// Web pages connected and on screen (`web.rs` counts them): while one is, the user already sees the card.
pub static VISIBLE: AtomicUsize = AtomicUsize::new(0);
/// When a page last said "visible" (it repeats every 20 s): a socket half-open after a network switch must not mute pushes for long.
pub static SEEN: AtomicU64 = AtomicU64::new(0);

/// The push services browsers use: huddled POSTs to the endpoint from inside the tailnet, so no other host.
const PUSH_HOSTS: &[&str] = &["web.push.apple.com", "fcm.googleapis.com", "updates.push.services.mozilla.com", ".notify.windows.com"];

/// Push services refuse payloads over about 4 KB, and a lock screen shows a few lines anyway.
const MAX_TEXT: usize = 200;

/// shortcut: a few devices at most; the oldest goes past this, a real list UI if that ever matters.
const MAX_SUBS: usize = 10;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct Sub {
    endpoint: String,
    keys: Value,
    /// The page's origin: the VAPID `sub` contact (Apple wants an https: or mailto: URL), so no email leaves the PC.
    origin: String,
    /// The `KINDS` this device wants; None (a subscription from before #166) = all but "done".
    #[serde(default)]
    kinds: Option<Vec<String>>,
}

/// What a device can be told: permission or plan, question, error or limit, CI or review of its PR, finished turn.
const KINDS: &[&str] = &["perm", "question", "error", "pr", "done"];

impl Sub {
    fn wants(&self, kinds: &[&str]) -> bool {
        kinds.iter().any(|k| self.kinds.as_ref().map_or(*k != "done", |w| w.iter().any(|x| x == k)))
    }
}

#[derive(Serialize, Deserialize, Default, Debug)]
struct Store {
    /// The VAPID private key, base64url.
    vapid: String,
    subs: Vec<Sub>,
}

impl Store {
    /// Check a subscription from `pushManager.subscribe()` and keep it, replacing one with the same endpoint.
    fn add(&mut self, sub: &Value, origin: &str) -> Result<(), String> {
        let (endpoint, keys) = (sub["endpoint"].as_str().unwrap_or_default(), sub["keys"].clone());
        let h = endpoint.strip_prefix("https://").map(host).unwrap_or_default();
        if !PUSH_HOSTS.iter().any(|p| if p.starts_with('.') { h.ends_with(p) } else { h == *p }) || !origin.starts_with("http") {
            return Err("bad subscription".into());
        }
        builder(endpoint, &keys)?;
        let kinds = sub["kinds"].as_array().map(|l| l.iter().filter_map(Value::as_str).filter(|k| KINDS.contains(k)).map(String::from).collect());
        self.remove(endpoint);
        self.subs.push(Sub { endpoint: endpoint.into(), keys, origin: origin.into(), kinds });
        if self.subs.len() > MAX_SUBS {
            self.subs.remove(0);
        }
        Ok(())
    }

    fn remove(&mut self, endpoint: &str) {
        self.subs.retain(|s| s.endpoint != endpoint);
    }

    fn key(&self) -> Option<ES256KeyPair> {
        ES256KeyPair::from_bytes(&B64::decode_vec(&self.vapid).ok()?).ok()
    }

    fn save(&self) {
        let p = file();
        let _ = fs::create_dir_all(p.parent().unwrap());
        let tmp = p.with_extension("tmp");
        let w = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)
            .and_then(|mut f| f.write_all(&serde_json::to_vec(self).unwrap_or_default()));
        if w.is_ok() {
            let _ = fs::rename(tmp, p);
        }
    }
}

fn file() -> PathBuf {
    state_file().with_file_name("push.json")
}

/// Loaded once; a key is made on first use and kept, or every phone would have to subscribe again.
static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| {
    let mut s: Store = fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if s.key().is_none() {
        s.vapid = B64::encode_string(&ES256KeyPair::generate().to_bytes());
        s.subs.clear(); // they were made for the old key
        s.save();
    }
    Mutex::new(s)
});

fn builder(endpoint: &str, keys: &Value) -> Result<WebPushBuilder, String> {
    serde_json::from_value(json!({ "endpoint": endpoint, "keys": keys })).map_err(|e| format!("subscription: {e}"))
}

/// The VAPID public key (uncompressed point, base64url): the page's `applicationServerKey`.
pub fn public_key() -> String {
    let k = STORE.lock().unwrap().key().expect("made at load");
    B64::encode_string(&k.public_key().public_key().to_bytes_uncompressed())
}

pub fn subscribe(sub: &Value, origin: &str) -> Result<(), String> {
    let mut s = STORE.lock().unwrap();
    s.add(sub, origin)?;
    s.save();
    Ok(())
}

pub fn unsubscribe(endpoint: &str) {
    let mut s = STORE.lock().unwrap();
    s.remove(endpoint);
    s.save();
}

/// Push a need to every subscribed device, unless a web page is on screen. Off the caller's thread.
pub fn send(kinds: &[&str], title: &str, body: &str, id: &str) {
    if VISIBLE.load(Ordering::Relaxed) > 0 && now().saturating_sub(SEEN.load(Ordering::Relaxed)) < 45 {
        return;
    }
    let (key, subs) = {
        let s = STORE.lock().unwrap();
        let subs: Vec<Sub> = s.subs.iter().filter(|x| x.wants(kinds)).cloned().collect();
        if subs.is_empty() {
            return;
        }
        (s.key().expect("made at load"), subs)
    };
    let cut = |t: &str| t.chars().take(MAX_TEXT).collect::<String>();
    let msg = json!({ "title": cut(title), "body": cut(body), "id": id }).to_string();
    thread::spawn(move || {
        let mut gone = vec![];
        for s in &subs {
            match deliver(&key, s, &msg) {
                Ok(200..=299) => {}
                // The device unsubscribed or the app was removed: the push service will never take it again.
                Ok(404 | 410) => gone.push(s.endpoint.clone()),
                Ok(c) => eprintln!("huddled: push: HTTP {c} from {}", host(&s.endpoint)),
                Err(e) => eprintln!("huddled: push: {e}"),
            }
        }
        if !gone.is_empty() {
            let mut s = STORE.lock().unwrap();
            s.subs.retain(|x| !gone.contains(&x.endpoint));
            s.save();
        }
    });
}

/// The host of a URL with or without its scheme.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    rest.split(['/', ':', '?']).next().unwrap_or(rest)
}

/// One encrypted push (RFC 8291 + VAPID) through curl; answers the HTTP status.
fn deliver(key: &ES256KeyPair, s: &Sub, msg: &str) -> Result<u16, String> {
    let req = builder(&s.endpoint, &s.keys)?
        .with_valid_duration(std::time::Duration::from_secs(3600))
        .with_vapid(key, &s.origin)
        .build(msg)
        .map_err(|e| e.to_string())?;
    let mut c = Command::new("curl");
    c.args(["-sS", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "15", "-X", "POST", "--data-binary", "@-", "-H", "Urgency: high"]);
    for (k, v) in req.headers().iter().filter(|(k, _)| *k != "content-length") {
        c.arg("-H").arg(format!("{k}: {}", v.to_str().map_err(|e| e.to_string())?));
    }
    let mut child = c.arg("--url").arg(req.uri().to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
    child.stdin.take().unwrap().write_all(req.body()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    String::from_utf8_lossy(&out.stdout).trim().parse().map_err(|_| format!("curl: {}", String::from_utf8_lossy(&out.stderr).trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real browser subscription shape (keys from the web-push-native docs).
    fn sub(endpoint: &str) -> Value {
        json!({ "endpoint": endpoint, "expirationTime": null, "keys": {
            "p256dh": "BLn9b-VR0ca83knDNZ32dCHGyjJp-1riX9ZTN40MqV8K_LpQmLqxC_DoHvqvFXO_nGdAB4W9dogZb_sM-uV4JbY",
            "auth": "_ordMnz7uTCmrpBTeUV4Bw" } })
    }

    #[test]
    fn add_checks_dedupes_and_caps() {
        let mut s = Store::default();
        assert!(s.add(&sub("http://web.push.apple.com/x"), "https://h").is_err(), "endpoint must be https");
        assert!(s.add(&sub("https://100.115.126.77:7878/api/x"), "https://h").is_err(), "only push services");
        assert!(s.add(&sub("https://web.push.apple.com.evil.example/x"), "https://h").is_err(), "exact host");
        s.add(&sub("https://wns2-par02p.notify.windows.com/w/?token=x"), "https://h").unwrap();
        s.subs.clear();
        assert!(s.add(&json!({ "endpoint": "https://fcm.googleapis.com/fcm/send/x", "keys": {} }), "https://h").is_err(), "keys required");
        s.add(&sub("https://web.push.apple.com/a"), "https://h").unwrap();
        s.add(&sub("https://web.push.apple.com/a"), "https://h").unwrap();
        assert_eq!(s.subs.len(), 1);
        for i in 0..MAX_SUBS + 2 {
            s.add(&sub(&format!("https://fcm.googleapis.com/fcm/send/{i}")), "https://h").unwrap();
        }
        assert_eq!(s.subs.len(), MAX_SUBS);
        assert_eq!(s.subs.last().unwrap().endpoint, format!("https://fcm.googleapis.com/fcm/send/{}", MAX_SUBS + 1));
        s.remove("https://fcm.googleapis.com/fcm/send/11");
        assert_eq!(s.subs.len(), MAX_SUBS - 1);
    }

    #[test]
    fn a_device_is_told_what_it_chose() {
        let mut s = Store::default();
        let mut add = |kinds: Value| {
            let mut v = sub("https://web.push.apple.com/a");
            v["kinds"] = kinds;
            s.add(&v, "https://h").unwrap();
            s.subs[0].clone()
        };
        let old = add(Value::Null);
        assert!(old.wants(&["perm"]) && old.wants(&["pr"]) && !old.wants(&["done"]), "as before the setting");
        let some = add(json!(["done", "nope", 3]));
        assert_eq!(some.kinds, Some(vec!["done".to_string()]));
        assert!(some.wants(&["done"]) && some.wants(&["question", "done"]) && !some.wants(&["question"]));
        assert!(!add(json!([])).wants(&["perm", "done"]), "none chosen: nothing");
        let stored: Sub = serde_json::from_value(json!({ "endpoint": "x", "keys": {}, "origin": "y" })).unwrap();
        assert_eq!(stored.kinds, None, "an older push.json still loads");
    }

    #[test]
    fn builds_a_signed_encrypted_request() {
        let mut s = Store { vapid: B64::encode_string(&ES256KeyPair::generate().to_bytes()), subs: vec![] };
        s.add(&sub("https://web.push.apple.com/a"), "https://huddle.example").unwrap();
        let k = s.key().unwrap();
        let req = builder(&s.subs[0].endpoint, &s.subs[0].keys).unwrap().with_vapid(&k, "https://huddle.example").build("hi").unwrap();
        // A long Bash command as the detail: cut like send() does, the request still fits a push service's 4 KB.
        let big = "x".repeat(10_000).chars().take(MAX_TEXT).collect::<String>();
        let long = builder(&s.subs[0].endpoint, &s.subs[0].keys).unwrap().build(json!({ "title": big, "body": big, "id": "id" }).to_string()).unwrap();
        assert!(long.body().len() < 4000);
        assert!(req.headers()["authorization"].to_str().unwrap().starts_with("vapid t="));
        assert_eq!(req.headers()["content-encoding"], "aes128gcm");
        assert_eq!(B64::decode_vec(&B64::encode_string(&k.public_key().public_key().to_bytes_uncompressed())).unwrap().len(), 65);
    }
}
