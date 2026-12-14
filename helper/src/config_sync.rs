//! One ordinary-user short task. No engine state, hooks, sockets or runtime lock.
use fs2::FileExt;
use reqwest::{header, Client, Method, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

pub const CAPABILITY: &str = "CW_CONFIG_SYNC_PROTOCOL_V1";
const BODY_LIMIT: usize = 900 * 1024;
const ENVELOPE_LIMIT: usize = 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Connection {
    provider: String,
    url: String,
    username: String,
    directory: String,
    name: String,
    #[serde(default)]
    automatic: bool,
}
impl Connection {
    // The canonical base URL includes the DAV path, not just the server origin.
    fn same_account(&self, other: &Self) -> bool {
        self.provider == other.provider && self.url == other.url && self.username == other.username
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
enum Request {
    Status {},
    Save {
        connection: Connection,
        password: Option<String>,
    },
    Test {
        connection: Option<Connection>,
        password: Option<String>,
    },
    Clear {},
    Exchange {
        direction: Direction,
        payload: Value,
    },
    Confirm {
        token: String,
        payload: Value,
    },
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Direction {
    Sync,
    Upload,
    Download,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct State {
    connection: Option<Connection>,
    #[serde(default)]
    protected_password: Vec<u8>,
    #[serde(default)]
    conditional: bool,
    #[serde(default)]
    paused: bool,
    base_hash: Option<String>,
    base_etag: Option<String>,
    pending: Option<Pending>,
    uncertain_hash: Option<String>,
    last_sync: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pending {
    token: String,
    hash: String,
    etag: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Envelope {
    format: String,
    version: u8,
    schema_version: u32,
    payload: Value,
}
struct Remote {
    bytes: Vec<u8>,
    payload: Value,
    hash: String,
    etag: Option<String>,
}

pub async fn run_cli() -> anyhow::Result<()> {
    let mut input = Vec::new();
    std::io::stdin()
        .take((ENVELOPE_LIMIT + 16 * 1024 + 1) as u64)
        .read_to_end(&mut input)?;
    let result = if input.len() > ENVELOPE_LIMIT + 16 * 1024 {
        Err("tooLarge")
    } else {
        match serde_json::from_slice::<Request>(&input) {
            Ok(request) => {
                match tokio::time::timeout(Duration::from_secs(45), execute(request)).await {
                    Ok(v) => v,
                    Err(_) => Err("writeUncertain"),
                }
            }
            Err(_) => Err("invalidRequest"),
        }
    };
    let mut output = match result {
        Ok(v) => v,
        Err(code) => json!({"ok":false,"error":{"code":code}}),
    };
    output["version"] = json!(1);
    output["capability"] = json!(CAPABILITY);
    let bytes = serde_json::to_vec(&output)?;
    std::io::stdout().lock().write_all(&bytes)?;
    std::io::stdout().flush()?;
    Ok(())
}
fn state_dir() -> Result<PathBuf> {
    let path = std::env::var_os("CW_CONFIG_SYNC_DIR")
        .map(PathBuf::from)
        .ok_or("storageFailed")?;
    if !path.is_absolute() {
        return Err("storageFailed");
    }
    fs::create_dir_all(&path).map_err(|_| "storageFailed")?;
    Ok(path)
}
fn load(dir: &Path) -> Result<State> {
    let path = dir.join("state.json");
    match fs::read(path) {
        Ok(b) if b.len() <= 128 * 1024 => serde_json::from_slice(&b).map_err(|_| "storageFailed"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        _ => Err("storageFailed"),
    }
}
fn save(dir: &Path, state: &State) -> Result<()> {
    crate::storage::write_json_with_backup(&dir.join("state.json"), state)
        .map_err(|_| "storageFailed")
}
fn status(state: &State) -> Value {
    json!({"ok":true,"state":if state.paused{"conflict"}else if state.connection.is_some(){"ready"}else{"unconfigured"},
        "connection":state.connection,"hasPassword":!state.protected_password.is_empty(),
        "conditional":state.conditional,"lastSync":state.last_sync})
}
fn hash(v: &Value) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).map_err(|_| "invalidSnapshot")?)
    ))
}
fn segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s != "."
        && s != ".."
        && !s.chars().any(|c| c.is_control() || "/\\%:?#".contains(c))
}
fn base_url(c: &Connection) -> Result<Url> {
    if !["jianguo", "custom"].contains(&c.provider.as_str())
        || c.username.is_empty()
        || c.username.len() > 256
        || c.username.contains(':')
        || c.url.len() > 2048
        || c.directory.len() > 512
        || !segment(&c.name)
    {
        return Err("invalidConnection");
    }
    if !c.directory.is_empty()
        && (c.directory.split('/').count() > 8 || !c.directory.split('/').all(segment))
    {
        return Err("invalidConnection");
    }
    let mut u = Url::parse(&c.url).map_err(|_| "invalidConnection")?;
    let test_http = std::env::var("CW_CONFIG_SYNC_TEST_HTTP").as_deref() == Ok("1")
        && [Some("127.0.0.1"), Some("localhost"), Some("[::1]")].contains(&u.host_str());
    if u.scheme() != "https" && !(u.scheme() == "http" && test_http) {
        return Err("invalidConnection");
    }
    if u.host_str().is_none()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err("invalidConnection");
    }
    if !u.path().ends_with('/') {
        u.path_segments_mut()
            .map_err(|_| "invalidConnection")?
            .push("");
    }
    Ok(u)
}
fn object_url(c: &Connection, name: &str) -> Result<Url> {
    let mut u = base_url(c)?;
    {
        let mut p = u.path_segments_mut().map_err(|_| "invalidConnection")?;
        p.pop_if_empty();
        for part in c.directory.split('/').filter(|s| !s.is_empty()) {
            p.push(part);
        }
        p.push(name);
    }
    Ok(u)
}
fn strong_etag(headers: &header::HeaderMap) -> Option<String> {
    headers
        .get(header::ETAG)
        .and_then(|h| h.to_str().ok())
        .filter(|s| {
            s.len() >= 2
                && s.len() < 2048
                && s.starts_with('"')
                && s.ends_with('"')
                && !s[1..s.len() - 1].contains('"')
        })
        .map(str::to_owned)
}
fn client() -> Result<Client> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(12))
        .user_agent("ConvenientWindow-ConfigSync/1")
        .build()
        .map_err(|_| "unavailable")
}
fn code(status: StatusCode) -> &'static str {
    match status.as_u16() {
        401 | 403 => "unauthorized",
        412 => "preconditionFailed",
        404 => "remoteMissing",
        _ => "unavailable",
    }
}
fn auth(
    client: &Client,
    method: Method,
    url: Url,
    c: &Connection,
    password: &str,
) -> reqwest::RequestBuilder {
    client
        .request(method, url)
        .basic_auth(&c.username, Some(password))
}
async fn bounded(mut response: reqwest::Response) -> Result<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|n| n > ENVELOPE_LIMIT as u64)
    {
        return Err("tooLarge");
    }
    let mut result = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "unavailable")? {
        if result.len() + chunk.len() > ENVELOPE_LIMIT {
            return Err("tooLarge");
        }
        result.extend_from_slice(&chunk);
    }
    Ok(result)
}
fn validate_payload(v: &Value) -> Result<()> {
    let object = v.as_object().ok_or("invalidSnapshot")?;
    if object.len() != 2 || !object.contains_key("settings") || !object.contains_key("preferences")
    {
        return Err("invalidSnapshot");
    }
    if serde_json::to_vec(v).map_err(|_| "invalidSnapshot")?.len() > BODY_LIMIT {
        return Err("tooLarge");
    }
    let settings = v["settings"].as_object().ok_or("invalidSnapshot")?;
    if settings.get("schemaVersion") != Some(&json!(9)) {
        return Err("futureSchema");
    }
    let keys = [
        "schemaVersion",
        "taskbarAppearance",
        "hotzonesEnabled",
        "showHotzoneHint",
        "edgeSize",
        "hoverDelayMs",
        "pollIntervalMs",
        "actionCooldownMs",
        "pausedApps",
        "hotzones",
        "edgeHide",
        "windowDrag",
        "topmostPin",
        "ocr",
        "mouseGestures",
    ];
    if keys.iter().any(|key| !settings.contains_key(*key))
        || settings
            .keys()
            .any(|key| key != "floatingStash" && !keys.contains(&key.as_str()))
        || settings["edgeHide"].get("monitorProfiles").is_some()
        || settings
            .get("floatingStash")
            .is_some_and(|stash| !stash.is_object() || stash.get("english").is_some())
    {
        return Err("invalidSnapshot");
    }
    let prefs = v["preferences"].as_object().ok_or("invalidSnapshot")?;
    for (key, value) in prefs {
        let allowed = match key.as_str() {
            "convenient-window-theme" => ["light", "dark", "system"].as_slice(),
            "convenient-window-language" => ["zh-CN", "en-US"].as_slice(),
            _ => return Err("invalidSnapshot"),
        };
        if !value.is_null() && !value.as_str().is_some_and(|s| allowed.contains(&s)) {
            return Err("invalidSnapshot");
        }
    }
    // Validate using the existing schema, while preserving unsupported host actions
    // in the original payload. Only the validation clone substitutes their kind.
    fn validate_actions(v: &mut Value) -> Result<()> {
        match v {
            Value::Object(m) => {
                if let Some(action) = m.get_mut("action") {
                    let a = action.as_object_mut().ok_or("invalidSnapshot")?;
                    let k = a
                        .get("kind")
                        .and_then(Value::as_str)
                        .ok_or("invalidSnapshot")?;
                    if k.is_empty()
                        || k.len() > 80
                        || a.keys().any(|k| k != "kind" && k != "value")
                        || a.get("value")
                            .is_some_and(|v| !v.is_string() && !v.is_null())
                    {
                        return Err("invalidSnapshot");
                    }
                    a.insert("kind".into(), json!("none"));
                }
                for x in m.values_mut() {
                    validate_actions(x)?;
                }
            }
            Value::Array(a) => {
                for x in a {
                    validate_actions(x)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    let mut typed = v["settings"].clone();
    validate_actions(&mut typed)?;
    serde_json::from_value::<crate::config::AppConfig>(typed).map_err(|_| "invalidSnapshot")?;
    Ok(())
}
fn decode(bytes: &[u8]) -> Result<Value> {
    if bytes.len() > ENVELOPE_LIMIT {
        return Err("tooLarge");
    }
    let env: Envelope = serde_json::from_slice(bytes).map_err(|_| "invalidSnapshot")?;
    if env.format != "convenient-window-sync" || env.version != 1 || env.schema_version != 9 {
        return Err("futureSchema");
    }
    validate_payload(&env.payload)?;
    Ok(env.payload)
}
fn encode(payload: Value) -> Result<Vec<u8>> {
    validate_payload(&payload)?;
    let b = serde_json::to_vec(&Envelope {
        format: "convenient-window-sync".into(),
        version: 1,
        schema_version: 9,
        payload,
    })
    .map_err(|_| "invalidSnapshot")?;
    if b.len() > ENVELOPE_LIMIT {
        return Err("tooLarge");
    }
    Ok(b)
}
async fn remote(client: &Client, c: &Connection, password: &str) -> Result<Option<Remote>> {
    let r = auth(
        client,
        Method::GET,
        object_url(c, &format!("{}.json", c.name))?,
        c,
        password,
    )
    .send()
    .await
    .map_err(|_| "unavailable")?;
    if r.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !r.status().is_success() {
        return Err(code(r.status()));
    }
    let etag = strong_etag(r.headers());
    let bytes = bounded(r).await?;
    let payload = decode(&bytes)?;
    let hash = hash(&payload)?;
    Ok(Some(Remote {
        bytes,
        payload,
        hash,
        etag,
    }))
}
async fn directories(client: &Client, c: &Connection, password: &str) -> Result<()> {
    let mut u = base_url(c)?;
    for part in c.directory.split('/').filter(|s| !s.is_empty()) {
        u.path_segments_mut()
            .map_err(|_| "invalidConnection")?
            .pop_if_empty()
            .push(part)
            .push("");
        let r = auth(
            client,
            Method::from_bytes(b"MKCOL").unwrap(),
            u.clone(),
            c,
            password,
        )
        .send()
        .await
        .map_err(|_| "unavailable")?;
        if !r.status().is_success() && r.status() != StatusCode::METHOD_NOT_ALLOWED {
            return Err(code(r.status()));
        }
    }
    Ok(())
}
async fn probe(client: &Client, c: &Connection, password: &str) -> Result<bool> {
    directories(client, c, password).await?;
    let url = object_url(c, &format!(".cw-probe-{}.json", Uuid::new_v4()))?;
    let create = auth(client, Method::PUT, url.clone(), c, password)
        .header(header::IF_NONE_MATCH, "*")
        .body("A")
        .send()
        .await
        .map_err(|_| "unavailable")?;
    if !create.status().is_success() {
        return Err(code(create.status()));
    }
    let result = async {
        let get = auth(client, Method::GET, url.clone(), c, password)
            .send()
            .await
            .map_err(|_| "unavailable")?;
        if !get.status().is_success() {
            return Err(code(get.status()));
        }
        let etag = strong_etag(get.headers());
        if bounded(get).await? != b"A" {
            return Ok(false);
        }
        let Some(mut etag) = etag else {
            return Ok(false);
        };
        let duplicate = auth(client, Method::PUT, url.clone(), c, password)
            .header(header::IF_NONE_MATCH, "*")
            .body("B")
            .send()
            .await
            .map_err(|_| "unavailable")?;
        let wrong = auth(client, Method::PUT, url.clone(), c, password)
            .header(header::IF_MATCH, "\"cw-must-not-match\"")
            .body("B")
            .send()
            .await
            .map_err(|_| "unavailable")?;
        if duplicate.status() != StatusCode::PRECONDITION_FAILED
            || wrong.status() != StatusCode::PRECONDITION_FAILED
        {
            return Ok(false);
        }
        // Several equal-sized updates catch second-granularity validators even
        // when the first update happens to cross the clock boundary.
        for body in ["C", "D", "E", "F"] {
            let good = auth(client, Method::PUT, url.clone(), c, password)
                .header(header::IF_MATCH, &etag)
                .body(body)
                .send()
                .await
                .map_err(|_| "unavailable")?;
            if !good.status().is_success() {
                return Ok(false);
            }
            let get = auth(client, Method::GET, url.clone(), c, password)
                .send()
                .await
                .map_err(|_| "unavailable")?;
            if !get.status().is_success() {
                return Ok(false);
            }
            let Some(next) = strong_etag(get.headers()).filter(|next| next != &etag) else {
                return Ok(false);
            };
            if bounded(get).await? != body.as_bytes() {
                return Ok(false);
            }
            let stale = auth(client, Method::PUT, url.clone(), c, password)
                .header(header::IF_MATCH, &etag)
                .body("B")
                .send()
                .await
                .map_err(|_| "unavailable")?;
            if stale.status() != StatusCode::PRECONDITION_FAILED {
                return Ok(false);
            }
            etag = next;
        }
        Ok(true)
    }
    .await;
    // Only our random probe object is deleted, never a configured snapshot.
    let _ = auth(client, Method::DELETE, url, c, password).send().await;
    result
}
fn backup(dir: &Path, bytes: &[u8]) -> Result<()> {
    let folder = dir.join("remote-backups");
    fs::create_dir_all(&folder).map_err(|_| "storageFailed")?;
    let name = format!(
        "{}-{}.json",
        chrono::Utc::now().format("%Y%m%dT%H%M%S"),
        Uuid::new_v4()
    );
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(folder.join(name))
        .map_err(|_| "storageFailed")?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| "storageFailed")
}
fn establish(state: &mut State, hash: String, etag: Option<String>) {
    state.paused = false;
    state.base_hash = Some(hash);
    state.base_etag = etag;
    state.pending = None;
    state.uncertain_hash = None;
    state.last_sync = Some(chrono::Utc::now().to_rfc3339());
}
async fn execute(request: Request) -> Result<Value> {
    if crate::windows_process::current_elevated().map_err(|_| "ordinaryUserRequired")? {
        return Err("ordinaryUserRequired");
    }
    let dir = state_dir()?;
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("sync.lock"))
        .map_err(|_| "storageFailed")?;
    lock.try_lock_exclusive().map_err(|_| "busy")?;
    let mut state = load(&dir)?;
    match request {
        Request::Status {} => return Ok(status(&state)),
        Request::Clear {} => {
            state = State::default();
            save(&dir, &state)?;
            match fs::remove_file(dir.join("state.json.bak")) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err("storageFailed"),
            }
            return Ok(status(&state));
        }
        Request::Save {
            mut connection,
            password,
        } => {
            connection.url = base_url(&connection)?.to_string();
            let mut old = state.connection.clone();
            if let Some(old) = &mut old {
                old.automatic = connection.automatic;
            }
            let keep_password = old.as_ref().is_some_and(|c| c.same_account(&connection))
                && password.as_ref().is_none_or(|p| {
                    unprotect(&state.protected_password).is_ok_and(|old| old == *p)
                });
            if !keep_password || old.as_ref() != Some(&connection) {
                let encrypted = if keep_password {
                    state.protected_password
                } else {
                    let secret = password
                        .filter(|s| !s.is_empty() && s.len() <= 4096)
                        .ok_or("passwordRequired")?;
                    protect(secret.as_bytes())?
                };
                state = State {
                    protected_password: encrypted,
                    ..State::default()
                };
            }
            if connection.automatic && !state.conditional {
                return Err("manualOnly");
            }
            state.connection = Some(connection);
            save(&dir, &state)?;
            return Ok(status(&state));
        }
        Request::Confirm { token, payload } => {
            validate_payload(&payload)?;
            let hash = hash(&payload)?;
            let p = state.pending.as_ref().ok_or("localChanged")?;
            if p.token != token || p.hash != hash {
                return Err("localChanged");
            }
            let etag = p.etag.clone();
            establish(&mut state, hash, etag);
            save(&dir, &state)?;
            let mut r = status(&state);
            r["state"] = json!("synced");
            return Ok(r);
        }
        Request::Test {
            connection,
            password,
        } => {
            let mut c = connection
                .or_else(|| state.connection.clone())
                .ok_or("notConfigured")?;
            c.url = base_url(&c)?.to_string();
            let p = match password {
                Some(p) if !p.is_empty() && p.len() <= 4096 => p,
                None if state
                    .connection
                    .as_ref()
                    .is_some_and(|s| s.same_account(&c)) =>
                {
                    unprotect(&state.protected_password)?
                }
                None => return Err("passwordRequired"),
                _ => return Err("invalidConnection"),
            };
            let conditional = probe(&client()?, &c, &p).await?;
            let mut saved = state.connection.clone();
            if let Some(saved) = &mut saved {
                saved.automatic = c.automatic;
            }
            if saved.as_ref() == Some(&c)
                && unprotect(&state.protected_password).is_ok_and(|old| old == p)
            {
                state.conditional = conditional;
                if !conditional {
                    if let Some(c) = &mut state.connection {
                        c.automatic = false;
                    }
                }
                save(&dir, &state)?;
            }
            let mut r = status(&state);
            r["conditional"] = json!(conditional);
            r["state"] = json!(if conditional {
                "connected"
            } else {
                "manualOnly"
            });
            return Ok(r);
        }
        Request::Exchange { direction, payload } => {
            validate_payload(&payload)?;
            let local_hash = hash(&payload)?;
            let c = state.connection.clone().ok_or("notConfigured")?;
            let p = unprotect(&state.protected_password)?;
            if direction == Direction::Sync && state.paused {
                return Err("conflict");
            }
            if direction == Direction::Sync && !state.conditional {
                return Err("manualOnly");
            }
            let client = client()?;
            let remote = remote(&client, &c, &p).await?;
            if direction == Direction::Sync && state.base_hash.is_none() {
                return Ok(json!({"ok":true,"state":"initial"}));
            }
            if direction == Direction::Sync {
                if let Some(r) = &remote {
                    if r.hash == local_hash {
                        establish(&mut state, local_hash, r.etag.clone());
                        save(&dir, &state)?;
                        let mut r = status(&state);
                        r["state"] = json!("synced");
                        return Ok(r);
                    }
                    // A timed-out prior PUT may have committed. Its exact bytes are
                    // the only basis on which a later request can resolve uncertainty.
                    if state.uncertain_hash.as_ref() == Some(&r.hash) {
                        state.base_hash = Some(r.hash.clone());
                        state.uncertain_hash = None;
                        save(&dir, &state)?;
                    }
                    let local_changed = state.base_hash.as_ref() != Some(&local_hash);
                    let remote_changed = state.base_hash.as_ref() != Some(&r.hash);
                    if local_changed && remote_changed {
                        state.paused = true;
                        save(&dir, &state)?;
                        return Err("conflict");
                    }
                    if !local_changed && !remote_changed {
                        return Ok(json!({"ok":true,"state":"synced"}));
                    }
                } else if state.base_hash.is_some() {
                    state.paused = true;
                    save(&dir, &state)?;
                    return Err("conflict");
                }
            }
            let download = direction == Direction::Download
                || (direction == Direction::Sync && state.base_hash.as_ref() == Some(&local_hash));
            if download {
                let remote = remote.ok_or("remoteMissing")?;
                let token = Uuid::new_v4().to_string();
                state.pending = Some(Pending {
                    token: token.clone(),
                    hash: remote.hash,
                    etag: remote.etag,
                });
                save(&dir, &state)?;
                return Ok(
                    json!({"ok":true,"state":"download","token":token,"payload":remote.payload}),
                );
            }
            if let Some(r) = &remote {
                backup(&dir, &r.bytes)?;
            }
            // Even weak servers require an explicit manual Upload. Automatic mode
            // never performs an unconditional write, including after a lost ETag.
            let etag = remote.as_ref().and_then(|r| r.etag.clone());
            if state.conditional && remote.is_some() && etag.is_none() {
                state.conditional = false;
                if let Some(c) = &mut state.connection {
                    c.automatic = false;
                }
                save(&dir, &state)?;
                return Err("manualOnly");
            }
            directories(&client, &c, &p).await?;
            let bytes = encode(payload)?;
            state.uncertain_hash = Some(local_hash.clone());
            save(&dir, &state)?;
            let mut put = auth(
                &client,
                Method::PUT,
                object_url(&c, &format!("{}.json", c.name))?,
                &c,
                &p,
            )
            .header(header::CONTENT_TYPE, "application/json");
            if remote.is_none() {
                put = put.header(header::IF_NONE_MATCH, "*");
            } else if let Some(etag) = etag {
                put = put.header(header::IF_MATCH, etag);
            }
            let response = put.body(bytes).send().await.map_err(|_| "writeUncertain")?;
            if !response.status().is_success() {
                state.uncertain_hash = None;
                if response.status() == StatusCode::PRECONDITION_FAILED {
                    state.paused = true;
                }
                save(&dir, &state)?;
                return Err(code(response.status()));
            }
            let etag = strong_etag(response.headers());
            // Re-read: a successful status alone does not prove the stored bytes.
            let actual = self::remote(&client, &c, &p)
                .await
                .map_err(|_| "writeUncertain")?
                .ok_or("writeUncertain")?;
            if actual.hash != local_hash {
                state.paused = true;
                save(&dir, &state)?;
                return Err("conflict");
            }
            establish(&mut state, local_hash, actual.etag.or(etag));
            save(&dir, &state)?;
            let mut r = status(&state);
            r["state"] = json!("uploaded");
            Ok(r)
        }
    }
}
fn protect(bytes: &[u8]) -> Result<Vec<u8>> {
    crypt(bytes, true)
}
fn unprotect(bytes: &[u8]) -> Result<String> {
    if bytes.is_empty() {
        return Err("notConfigured");
    }
    String::from_utf8(crypt(bytes, false)?).map_err(|_| "storageFailed")
}
fn crypt(bytes: &[u8], protecting: bool) -> Result<Vec<u8>> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{LocalFree, HLOCAL},
            Security::Cryptography::{
                CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
            },
        },
    };
    if bytes.len() > 32 * 1024 {
        return Err("invalidConnection");
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if protecting {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
        .map_err(|_| "storageFailed")?;
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(output.pbData as *mut _));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn floating_stash_sync_preserves_auto_avoid_and_rejects_runtime_language() {
        let config = serde_json::to_value(crate::config::AppConfig::default()).unwrap();
        let mut settings = json!({ "schemaVersion": 9, "hotzonesEnabled": true });
        for key in [
            "taskbarAppearance",
            "showHotzoneHint",
            "edgeSize",
            "hoverDelayMs",
            "pollIntervalMs",
            "actionCooldownMs",
            "pausedApps",
            "hotzones",
            "edgeHide",
            "windowDrag",
            "topmostPin",
            "ocr",
            "mouseGestures",
        ] {
            settings[key] = config[key].clone();
        }
        settings["edgeHide"]
            .as_object_mut()
            .unwrap()
            .remove("monitorProfiles");
        let mut payload = json!({ "settings": settings, "preferences": {} });
        assert!(validate_payload(&payload).is_ok());
        payload["settings"]["floatingStash"] = json!({ "autoAvoid": false });
        assert_eq!(decode(&encode(payload.clone()).unwrap()).unwrap(), payload);
        payload["settings"]["floatingStash"]["english"] = json!(true);
        assert_eq!(encode(payload.clone()).unwrap_err(), "invalidSnapshot");
        let remote = serde_json::to_vec(&Envelope {
            format: "convenient-window-sync".into(),
            version: 1,
            schema_version: 9,
            payload,
        })
        .unwrap();
        assert_eq!(decode(&remote).unwrap_err(), "invalidSnapshot");
    }

    #[test]
    fn gesture_coordinates_survive_json_roundtrip_exactly() {
        for expected in [
            0.22698412698412698_f64,
            0.40476190476190477,
            0.43015873015873013,
            0.12214834900001485,
        ] {
            let value = serde_json::json!({"point": {"x": expected, "y": expected}});
            let encoded = serde_json::to_vec(&value).unwrap();
            let decoded: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
            assert_eq!(
                decoded["point"]["x"].as_f64().unwrap().to_bits(),
                expected.to_bits()
            );
            assert_eq!(decoded, value);
        }
    }
    use super::*;
    #[test]
    fn credentials_are_user_protected_and_roundtrip() {
        let secret = b"test-not-a-real-password";
        let encrypted = protect(secret).unwrap();
        assert!(!encrypted.windows(secret.len()).any(|v| v == secret));
        assert_eq!(unprotect(&encrypted).unwrap().as_bytes(), secret);
        assert!(unprotect(b"damaged").is_err());
    }
    #[test]
    fn urls_and_paths_cannot_escape_or_embed_credentials() {
        let mut c = Connection {
            provider: "custom".into(),
            url: "https://example.org/dav/".into(),
            username: "user".into(),
            directory: "settings/sub".into(),
            name: "default".into(),
            automatic: false,
        };
        assert_eq!(
            object_url(&c, "default.json").unwrap().as_str(),
            "https://example.org/dav/settings/sub/default.json"
        );
        for bad in ["../other", "a//b", "%2e%2e", "a\\b"] {
            c.directory = bad.into();
            assert!(base_url(&c).is_err());
        }
        c.directory = "settings".into();
        for bad in [
            "http://example.org/",
            "https://u:p@example.org/",
            "https://example.org/?key=1",
        ] {
            c.url = bad.into();
            assert!(base_url(&c).is_err());
        }
    }
    #[test]
    fn requests_have_a_closed_schema() {
        assert!(
            serde_json::from_value::<Request>(json!({"action":"status","path":"C:/"})).is_err()
        );
        assert!(serde_json::from_value::<Request>(json!({"action":"status"})).is_ok());
    }
    #[test]
    fn etag_requires_strong_quoted_value() {
        let mut h = header::HeaderMap::new();
        for v in ["W/\"1\"", "plain", "\"a\"b\""] {
            h.insert(header::ETAG, v.parse().unwrap());
            assert!(strong_etag(&h).is_none());
        }
        h.insert(header::ETAG, "\"1\"".parse().unwrap());
        assert_eq!(strong_etag(&h), Some("\"1\"".into()));
    }
}
