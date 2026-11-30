//! Sign-in reads against fixtures: the files each client writes, the answers each endpoint gives,
//! and the one property that matters most — the token reaches the provider's request and nothing
//! else, not an error, not a reading, not a painted line, not the frame report.

#![cfg(test)]

use super::super::chip::Source;
use super::*;
use eframe::egui;
use std::cell::RefCell;

/// The token every fixture carries, so any leak is a plain substring search.
const TOKEN: &str = "fixture-secret-7f3a9c";
const NOW: i64 = 1_800_000_000;

/// A JWT whose payload expires at `exp` and whose signature is the fixture token.
fn jwt(exp: i64) -> String {
    use base64::Engine;
    let encode = |text: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text);
    format!(
        "{}.{}.{TOKEN}",
        encode(r#"{"alg":"none"}"#),
        encode(&format!(r#"{{"exp":{exp}}}"#))
    )
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "ivy-oauth-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn codex_file(folder: &Folder, exp: i64) -> PathBuf {
    folder.file(
        "auth.json",
        &format!(
            r#"{{"OPENAI_API_KEY":null,"tokens":{{"access_token":"{}","account_id":"acct-1","refresh_token":"r"}}}}"#,
            jwt(exp)
        ),
    )
}

fn claude_file(folder: &Folder, expires_ms: i64) -> PathBuf {
    folder.file(
        ".credentials.json",
        &format!(
            r#"{{"claudeAiOauth":{{"accessToken":"{TOKEN}","refreshToken":"r","expiresAt":{expires_ms}}}}}"#
        ),
    )
}

/// A transport that records what it was asked and answers with a fixed status and body.
/// A request as the fake transport saw it: its URL and its headers.
type Asked = (String, Vec<(String, String)>);

struct Fake {
    status: u16,
    retry_after: Option<u64>,
    body: String,
    asked: RefCell<Vec<Asked>>,
}

impl Fake {
    fn answering(status: u16, body: &str) -> Self {
        Self {
            status,
            retry_after: None,
            body: body.into(),
            asked: RefCell::default(),
        }
    }
}

impl Transport for Fake {
    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, Option<u64>, String), ()> {
        let headers = headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();
        self.asked.borrow_mut().push((url.to_owned(), headers));
        Ok((self.status, self.retry_after, self.body.clone()))
    }
}

const CODEX_BODY: &str = r#"{
    "plan_type": "plus",
    "rate_limit": {
        "primary_window": {"used_percent": 85, "reset_at": 1800300000, "limit_window_seconds": 604800},
        "secondary_window": {"used_percent": 42, "reset_at": 1800010000, "limit_window_seconds": 18000}
    },
    "additional_rate_limits": [
        {"limit_name": "GPT-5 Codex", "rate_limit": {"primary_window": {"used_percent": 7, "reset_at": 1800020000, "limit_window_seconds": 18000}}}
    ]
}"#;

const CLAUDE_BODY: &str = r#"{
    "five_hour": {"utilization": 38.0, "resets_at": "2027-01-15T18:26:00+00:00"},
    "seven_day": {"utilization": 6.0, "resets_at": "2027-01-18T09:00:00Z"},
    "seven_day_opus": null,
    "seven_day_sonnet": {"utilization": 140, "resets_at": "2027-01-18T09:00:00Z"}
}"#;

#[test]
fn each_client_keeps_its_sign_in_where_its_variable_or_home_says() {
    let home = std::env::temp_dir().join("home");
    let none = |_: &str| None;
    assert_eq!(
        sign_in_path(Agent::Codex, none, Some(&home)),
        Ok(Some(home.join(".codex").join("auth.json")))
    );
    assert_eq!(
        sign_in_path(Agent::Claude, none, Some(&home)),
        Ok(Some(home.join(".claude").join(".credentials.json")))
    );
    let elsewhere = std::env::temp_dir().join("elsewhere");
    let set = |name: &str| (name == "CODEX_HOME").then(|| elsewhere.clone().into_os_string());
    assert_eq!(
        sign_in_path(Agent::Codex, set, Some(&home)),
        Ok(Some(elsewhere.join("auth.json")))
    );
    let relative = |_: &str| Some(OsString::from("relative"));
    assert_eq!(
        sign_in_path(Agent::Claude, relative, Some(&home)),
        Err(Problem::Profile),
        "an explicit unsupported profile cannot select another account"
    );
    assert_eq!(sign_in_path(Agent::Claude, none, None), Ok(None));
}

/// Both files parse, an expired token is not sent, and a file with no sign-in — none at all, an
/// API key, a Claude file holding only MCP logins, the token in the wrong field — falls back.
#[test]
fn sign_in_files_parse_and_expired_or_absent_ones_do_not_send() {
    let folder = Folder::new("files");
    let codex = read_sign_in(Agent::Codex, &codex_file(&folder, NOW + 3600), NOW)
        .unwrap()
        .unwrap();
    assert_eq!(codex.token.0, jwt(NOW + 3600));
    assert_eq!(codex.account.as_deref(), Some("acct-1"));
    let claude = read_sign_in(Agent::Claude, &claude_file(&folder, (NOW + 60) * 1000), NOW)
        .unwrap()
        .unwrap();
    assert_eq!(claude.token.0, TOKEN);
    assert!(!format!("{claude:?}{codex:?}").contains(TOKEN));

    assert_eq!(
        read_sign_in(Agent::Codex, &codex_file(&folder, NOW - 1), NOW).err(),
        Some(Problem::SignIn)
    );
    assert_eq!(
        read_sign_in(Agent::Claude, &claude_file(&folder, NOW * 1000), NOW).err(),
        Some(Problem::SignIn)
    );
    for (agent, name, text) in [
        (
            Agent::Codex,
            "key.json",
            r#"{"OPENAI_API_KEY":"sk-x","tokens":null}"#,
        ),
        (
            Agent::Claude,
            "mcp.json",
            r#"{"mcpOAuth":{"a":{"accessToken":"x"}}}"#,
        ),
        (
            Agent::Claude,
            "wrong.json",
            &format!(r#"{{"claudeAiOauth":{{"token":"{TOKEN}"}}}}"#),
        ),
    ] {
        let read = read_sign_in(agent, &folder.file(name, text), NOW);
        assert!(matches!(read, Ok(None)), "{name}");
    }
    assert!(matches!(
        read_sign_in(Agent::Codex, &folder.0.join("missing.json"), NOW),
        Ok(None)
    ));
    let broken = folder.file("broken.json", &format!("{{\"tokens\": \"{TOKEN}"));
    let read = read_sign_in(Agent::Codex, &broken, NOW);
    assert_eq!(read.as_ref().err(), Some(&Problem::Unreadable));
    assert!(!format!("{read:?}").contains(TOKEN));
}

/// The token goes in the Authorization header of a request to the provider's own fixed host —
/// the positive control — and in nothing that comes back, even when the server echoes it.
#[test]
fn the_token_reaches_only_the_providers_request() {
    let folder = Folder::new("fetch");
    let sign_in = read_sign_in(Agent::Codex, &codex_file(&folder, NOW + 3600), NOW)
        .unwrap()
        .unwrap();
    let fake = Fake::answering(200, CODEX_BODY);
    let reading = fetch(Agent::Codex, sign_in, &fake, NOW).unwrap();
    let asked = fake.asked.borrow();
    let (url, headers) = &asked[0];
    assert_eq!(url, "https://chatgpt.com/backend-api/wham/usage");
    let header = |name: &str| {
        headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    assert!(header("Authorization").is_some_and(|value| value.ends_with(TOKEN)));
    assert_eq!(header("ChatGPT-Account-Id"), Some("acct-1"));
    assert!(!format!("{reading:?}").contains(TOKEN));

    let claude = read_sign_in(Agent::Claude, &claude_file(&folder, (NOW + 60) * 1000), NOW)
        .unwrap()
        .unwrap();
    let echo = Fake::answering(401, &format!(r#"{{"error":"invalid token {TOKEN}"}}"#));
    let refused = fetch(Agent::Claude, claude, &echo, NOW);
    assert_eq!(refused.as_ref().err(), Some(&Problem::SignIn));
    assert_eq!(
        echo.asked.borrow()[0].0,
        "https://api.anthropic.com/api/oauth/usage"
    );
    let said = format!("{refused:?}{}", Problem::SignIn.text(Agent::Claude));
    assert!(!said.contains(TOKEN), "{said}");
    assert_eq!(
        Problem::SignIn.text(Agent::Claude),
        "Sign in again by using Claude."
    );
}

#[test]
fn a_busy_or_unknown_answer_is_a_fixed_problem() {
    let folder = Folder::new("status");
    for (status, retry_after, expected) in [
        (429, Some(90), Problem::Busy(90)),
        (429, None, Problem::Busy(300)),
        (500, None, Problem::Unreachable),
        (403, None, Problem::SignIn),
    ] {
        let sign_in = read_sign_in(Agent::Claude, &claude_file(&folder, (NOW + 60) * 1000), NOW)
            .unwrap()
            .unwrap();
        let mut fake = Fake::answering(status, TOKEN);
        fake.retry_after = retry_after;
        assert_eq!(
            fetch(Agent::Claude, sign_in, &fake, NOW).err(),
            Some(expected)
        );
    }
}

/// Codex's windows come by length, the 5-hour first; extra limits keep their name; the plan is
/// read; a share out of range is no figure, never 0 %.
#[test]
fn codex_usage_parses_windows_by_length_and_its_plan() {
    let reading = parse_codex(CODEX_BODY, NOW).unwrap();
    let names: Vec<_> = reading
        .windows
        .iter()
        .map(|named| named.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["5-hour session", "Weekly", "GPT-5 Codex · 5-hour session"]
    );
    assert_eq!(reading.window(FIVE_HOURS).unwrap().used, Some(42.0));
    assert_eq!(reading.window(WEEK).unwrap().used, Some(85.0));
    assert_eq!(reading.window(WEEK).unwrap().resets_at, Some(1_800_300_000));
    assert_eq!(reading.plan.as_deref(), Some("Plus"));
    let weekly_only = r#"{"rate_limit":{"primary_window":{"used_percent":101,"reset_at":1800300000,"limit_window_seconds":604800},"secondary_window":null}}"#;
    let reading = parse_codex(weekly_only, NOW).unwrap();
    assert_eq!(reading.windows.len(), 1);
    assert_eq!(reading.window(WEEK).unwrap().used, None);
    assert_eq!(
        parse_codex(r#"{"rate_limit":null}"#, NOW).err(),
        Some(Problem::NoWindows)
    );
    assert_eq!(
        parse_codex("not json", NOW).err(),
        Some(Problem::Unexpected)
    );
}

#[test]
fn claude_usage_parses_five_hours_weekly_and_model_weeks() {
    let reading = parse_claude(CLAUDE_BODY, NOW).unwrap();
    let names: Vec<_> = reading
        .windows
        .iter()
        .map(|named| named.name.as_str())
        .collect();
    assert_eq!(names, ["5-hour session", "Weekly", "Sonnet · Weekly"]);
    let five = reading.window(FIVE_HOURS).unwrap();
    assert_eq!(five.used, Some(38.0));
    assert_eq!(
        five.resets_at,
        Some(
            chrono::DateTime::parse_from_rfc3339("2027-01-15T18:26:00Z")
                .unwrap()
                .timestamp()
        )
    );
    assert_eq!(reading.windows[2].window.used, None, "140 % is no figure");
    assert_eq!(parse_claude("{}", NOW).err(), Some(Problem::NoWindows));
}

fn read_codex() -> Result<Option<Reading>, Problem> {
    Ok(Some(
        parse_codex(CODEX_BODY, chrono::Utc::now().timestamp()).unwrap(),
    ))
}

fn no_sign_in() -> Result<Option<Reading>, Problem> {
    Ok(None)
}

fn refused() -> Result<Option<Reading>, Problem> {
    let folder = Folder::new("refused");
    let sign_in = read_sign_in(Agent::Codex, &codex_file(&folder, NOW + 3600), NOW)
        .unwrap()
        .unwrap();
    let echo = Fake::answering(401, TOKEN);
    fetch(Agent::Codex, sign_in, &echo, NOW).map(Some)
}

/// A reading becomes the chip's source; no sign-in on disk hands back to the client's own read;
/// a refused sign-in keeps the last reading, greyed, saying to sign in again; turning the reads
/// off forgets everything at once.
#[test]
fn the_feed_reads_falls_back_greys_and_forgets() {
    let ctx = egui::Context::default();
    let mut feeds = Feeds::default();
    assert_eq!(feeds.codex.source(NOW), None, "off by default");
    feeds.codex.stub(read_codex);
    assert!(matches!(feeds.codex.source(NOW), Some(Source::Waiting(_))));
    feeds.begin_pass(&ctx, std::time::Instant::now());
    feeds.codex.wait_for_reply();
    let Some(Source::Read(reading)) = feeds.codex.source(NOW) else {
        panic!("a reading was expected");
    };
    assert!(!reading.stale);

    feeds.codex.stub(refused);
    feeds
        .codex
        .set_finished_for_test(std::time::Instant::now() - Duration::from_secs(301));
    feeds.begin_pass(&ctx, std::time::Instant::now());
    feeds.codex.wait_for_reply();
    let Some(Source::Read(reading)) = feeds.codex.source(NOW) else {
        panic!("the last reading is kept");
    };
    assert!(reading.stale);
    assert_eq!(
        reading.last_failure.as_deref(),
        Some("Sign in again by using Codex.")
    );

    feeds.codex.disable_for_test();
    assert_eq!(feeds.codex.source(NOW), None);
    feeds.codex.stub(no_sign_in);
    feeds.begin_pass(&ctx, std::time::Instant::now());
    feeds.codex.wait_for_reply();
    assert_eq!(
        feeds.codex.source(NOW),
        None,
        "no sign-in: the fallback is the source"
    );
}

/// Five minutes after the last read, or a minute after it once a view opens; a provider that
/// asked to wait is waited for.
#[test]
fn the_feed_reads_on_its_cadence_and_sooner_when_a_view_opens() {
    let mut feeds = Feeds::default();
    let now = std::time::Instant::now();
    assert_eq!(feeds.codex.due_for_test(now), None, "off");
    feeds.codex.stub(no_sign_in);
    assert_eq!(feeds.codex.due_for_test(now), Some(Duration::ZERO));
    feeds
        .codex
        .set_finished_for_test(now - Duration::from_secs(90));
    assert_eq!(
        feeds.codex.due_for_test(now),
        Some(Duration::from_secs(210))
    );
    feeds.opened();
    assert_eq!(feeds.codex.due_for_test(now), Some(Duration::ZERO));
    feeds
        .codex
        .set_finished_for_test(now - Duration::from_secs(30));
    assert_eq!(
        feeds.codex.due_for_test(now),
        Some(Duration::from_secs(270))
    );
}

/// Through a real window: the chip, its summary, AI usage and the frame report never carry the
/// token, after a refused read whose server echoed it.
#[test]
fn the_token_is_never_painted_or_reported() {
    let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
    window.chrome.enable();
    window.headers = window.headers.integrated(true);
    let ctx = egui::Context::default();
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 2400.0));
    let mut texts = Vec::new();
    let mut pass = |window: &mut crate::Window, events: Vec<egui::Event>| {
        let mut frame = eframe::Frame::_new_kittest();
        eframe::App::logic(window, &ctx, &mut frame);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(area),
                events,
                ..Default::default()
            },
            |ui| eframe::App::ui(window, ui, &mut frame),
        );
        output.textures_delta.clear();
        for shape in &output.shapes {
            if let egui::Shape::Text(text) = &shape.shape {
                texts.push(text.galley.text().to_owned());
            }
        }
    };
    window.usage.oauth.codex.stub(read_codex);
    pass(&mut window, vec![]);
    window.usage.oauth.codex.wait_for_reply();
    window.usage.oauth.codex.stub(refused);
    window
        .usage
        .oauth
        .codex
        .set_finished_for_test(std::time::Instant::now() - Duration::from_secs(301));
    pass(&mut window, vec![]);
    window.usage.oauth.codex.wait_for_reply();
    for _ in 0..2 {
        pass(&mut window, vec![]);
    }
    let chip = crate::chrome::strip(&window, area)
        .chip
        .expect("the chip is shown");
    let at = window.usage.chip.hugged(chip).center();
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    pass(
        &mut window,
        vec![egui::Event::PointerMoved(at), press(true)],
    );
    pass(&mut window, vec![press(false)]);
    pass(&mut window, vec![]);
    crate::usage::open(&mut window, &ctx);
    for _ in 0..3 {
        pass(&mut window, vec![]);
    }
    // AI usage's sign-in section, painted on its own: in the modal it sits below the fold.
    let mut output = ctx.run_ui(Default::default(), |ui| window.usage.oauth.show(ui));
    output.textures_delta.clear();
    for shape in &output.shapes {
        if let egui::Shape::Text(text) = &shape.shape {
            texts.push(text.galley.text().to_owned());
        }
    }
    let mut report = Vec::new();
    window.usage.publish(&mut report).unwrap();
    let report = String::from_utf8(report).unwrap();
    // The positive control: the refusal reached the screen.
    assert!(
        texts
            .iter()
            .any(|text| text == "Sign in again by using Codex."),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|text| text.contains("Read the allowance with this sign-in"))
    );
    assert!(!texts.iter().any(|text| text.contains(TOKEN)));
    assert!(!report.contains(TOKEN));
    assert!(!format!("{:?}", window.usage.oauth.codex.source(NOW)).contains(TOKEN));
}

/// One read of each installed client's sign-in against its provider, with the person's own
/// account, run by hand with `--ignored`. It prints field names, window lengths and the status
/// only — never a token, an account or a figure.
#[test]
#[ignore = "reads the person's own sign-ins and asks the providers once each"]
fn installed_sign_ins_read_the_providers_once() {
    let home = std::env::home_dir();
    let now = chrono::Utc::now().timestamp();
    for agent in [Agent::Codex, Agent::Claude] {
        let path = sign_in_path(agent, |name| std::env::var_os(name), home.as_deref());
        let Ok(Some(path)) = path else { continue };
        let sign_in = match read_sign_in(agent, &path, now) {
            Ok(Some(sign_in)) => sign_in,
            other => {
                eprintln!(
                    "EVIDENCE {agent:?} sign-in: {:?}",
                    other.map(|found| found.is_some())
                );
                continue;
            }
        };
        eprintln!(
            "EVIDENCE {agent:?} sign-in found, account header: {}",
            sign_in.account.is_some()
        );
        let recorder = Recorder::default();
        let result = fetch(agent, sign_in, &recorder, now);
        eprintln!(
            "EVIDENCE {agent:?} status={:?} keys={:?}",
            recorder.status.borrow(),
            recorder.keys.borrow()
        );
        match result {
            Ok(reading) => eprintln!(
                "EVIDENCE {agent:?} windows={:?} plan_present={}",
                reading
                    .windows
                    .iter()
                    .map(|named| (
                        named.name.clone(),
                        named.length,
                        named.window.used.is_some()
                    ))
                    .collect::<Vec<_>>(),
                reading.plan.is_some()
            ),
            Err(problem) => eprintln!("EVIDENCE {agent:?} problem={problem:?}"),
        }
    }
}

/// The real transport, recording only the status and the top-level keys of the answer.
#[derive(Default)]
struct Recorder {
    status: RefCell<Option<u16>>,
    keys: RefCell<Vec<String>>,
}

impl Transport for Recorder {
    fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<(u16, Option<u64>, String), ()> {
        let answer = Https.get(url, headers)?;
        *self.status.borrow_mut() = Some(answer.0);
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&answer.2) {
            *self.keys.borrow_mut() = map.keys().cloned().collect();
        }
        Ok(answer)
    }
}

#[test]
fn an_explicit_relative_profile_never_selects_the_default_home() {
    let home = std::env::temp_dir().join("personal-home");
    let relative = |_: &str| Some(OsString::from("work-profile"));
    let selected = sign_in_path(Agent::Codex, relative, Some(&home));
    assert_eq!(selected, Err(Problem::Profile));
}

#[test]
fn a_long_provider_wait_is_not_shortened() {
    let folder = Folder::new("long-wait");
    let sign_in = read_sign_in(Agent::Claude, &claude_file(&folder, (NOW + 60) * 1000), NOW)
        .unwrap()
        .unwrap();
    let mut fake = Fake::answering(429, "{}");
    fake.retry_after = Some(7200);
    assert_eq!(
        fetch(Agent::Claude, sign_in, &fake, NOW).err(),
        Some(Problem::Busy(7200))
    );
}

#[test]
fn a_codex_response_for_another_supplied_account_is_refused() {
    let folder = Folder::new("response-account");
    let sign_in = read_sign_in(Agent::Codex, &codex_file(&folder, NOW + 60), NOW)
        .unwrap()
        .unwrap();
    let mut body: Value = serde_json::from_str(CODEX_BODY).unwrap();
    body["account_id"] = Value::String("other-account".into());
    let fake = Fake::answering(200, &body.to_string());
    assert_eq!(
        fetch(Agent::Codex, sign_in, &fake, NOW).err(),
        Some(Problem::SignIn)
    );
}

fn identity_file(folder: &Folder, user: &str) -> PathBuf {
    use base64::Engine;
    let claims = serde_json::json!({"https://api.openai.com/auth": {"chatgpt_user_id": user, "chatgpt_account_id": "acct-1"}});
    let id_token = format!(
        "e30.{}.fixture",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    folder.file("auth.json", &serde_json::json!({"tokens": {"access_token": jwt(NOW + 3600), "id_token": id_token, "account_id": "acct-1"}}).to_string())
}

#[test]
fn response_identity_checks_known_users_even_in_a_shared_account() {
    let folder = Folder::new("response-user");
    let path = identity_file(&folder, "user-a");
    for (supplied_user, accepted) in [
        (Some("user-a"), true),
        (Some("user-b"), false),
        (None, true),
    ] {
        let mut body: Value = serde_json::from_str(CODEX_BODY).unwrap();
        body["account_id"] = Value::String("acct-1".into());
        if let Some(user) = supplied_user {
            body["user_id"] = Value::String(user.into());
        }
        let fake = Fake::answering(200, &body.to_string());
        let sign_in = read_sign_in(Agent::Codex, &path, NOW).unwrap().unwrap();
        assert_eq!(fetch(Agent::Codex, sign_in, &fake, NOW).is_ok(), accepted);
    }
}

#[test]
fn explicit_profiles_send_only_the_selected_credential_and_never_fall_back_home() {
    let home = Folder::new("personal-home");
    let work = Folder::new("work-home");
    std::fs::create_dir_all(home.0.join(".codex")).unwrap();
    std::fs::write(
        home.0.join(".codex/auth.json"),
        r#"{"tokens":{"access_token":"personal-token"}}"#,
    )
    .unwrap();
    codex_file(&work, NOW + 3600);
    let cancelled = AtomicBool::new(false);
    let fake = Fake::answering(200, CODEX_BODY);
    let path = sign_in_path(Agent::Codex, |_| Some(work.0.clone().into()), Some(&home.0));
    let outcome = read_using(Agent::Codex, path, NOW, &cancelled, &fake);
    assert!(outcome.result.is_ok());
    let asked = fake.asked.borrow();
    assert_eq!(asked.len(), 1);
    let authorization = &asked[0]
        .1
        .iter()
        .find(|(name, _)| name == "Authorization")
        .unwrap()
        .1;
    assert!(authorization.ends_with(TOKEN));
    assert!(!authorization.contains("personal-token"));
    drop(asked);
    let fake = Fake::answering(200, CODEX_BODY);
    let relative = sign_in_path(Agent::Codex, |_| Some("work-profile".into()), Some(&home.0));
    let outcome = read_using(Agent::Codex, relative, NOW, &cancelled, &fake);
    assert_eq!(outcome.result.err(), Some(Problem::Profile));
    assert!(fake.asked.borrow().is_empty());
}

struct Rotating<'a> {
    path: &'a std::path::Path,
    replacement: String,
    status: u16,
}
impl Transport for Rotating<'_> {
    fn get(&self, _: &str, _: &[(&str, String)]) -> Result<(u16, Option<u64>, String), ()> {
        std::fs::write(self.path, &self.replacement).unwrap();
        Ok((self.status, None, CODEX_BODY.into()))
    }
}

#[test]
fn a_request_completed_after_a_sign_in_switch_cannot_publish_the_previous_owner() {
    let folder = Folder::new("rotate-during-request");
    let cancelled = AtomicBool::new(false);
    for status in [200, 500] {
        let path = identity_file(&folder, "user-a");
        let before = credentials::load(Agent::Codex, &path)
            .unwrap()
            .unwrap()
            .owner;
        identity_file(&folder, "user-b");
        let replacement = std::fs::read_to_string(&path).unwrap();
        identity_file(&folder, "user-a");
        let transport = Rotating {
            path: &path,
            replacement,
            status,
        };
        let outcome = read_using(
            Agent::Codex,
            Ok(Some(path.clone())),
            NOW,
            &cancelled,
            &transport,
        );
        assert_eq!(outcome.result.as_ref().err(), Some(&Problem::SignIn));
        assert_ne!(outcome.owner, Some(before));
        assert_eq!(
            outcome.owner,
            Some(
                credentials::load(Agent::Codex, &path)
                    .unwrap()
                    .unwrap()
                    .owner
            )
        );
        assert!(!format!("{outcome:?}").contains(TOKEN));
    }
}

#[test]
fn failures_keep_only_the_credential_owner_actually_read() {
    let folder = Folder::new("failure-owner");
    let cancelled = AtomicBool::new(false);
    let path = identity_file(&folder, "user-a");
    let good = read_using(
        Agent::Codex,
        Ok(Some(path.clone())),
        NOW,
        &cancelled,
        &Fake::answering(200, CODEX_BODY),
    );
    let same = read_using(
        Agent::Codex,
        Ok(Some(path.clone())),
        NOW,
        &cancelled,
        &Fake::answering(500, "{}"),
    );
    assert!(good.owner.is_some());
    assert_eq!(good.owner, same.owner);
    identity_file(&folder, "user-b");
    let other = read_using(
        Agent::Codex,
        Ok(Some(path.clone())),
        NOW,
        &cancelled,
        &Fake::answering(500, "{}"),
    );
    assert_ne!(good.owner, other.owner);
    std::fs::write(&path, "not json").unwrap();
    let unknown = read_using(
        Agent::Codex,
        Ok(Some(path)),
        NOW,
        &cancelled,
        &Fake::answering(500, "{}"),
    );
    assert_eq!(unknown.owner, None);
    assert_eq!(unknown.result.err(), Some(Problem::Unreadable));
}

#[test]
fn an_expired_credential_reports_its_owner_without_sending_it() {
    let folder = Folder::new("expired-owner");
    let path = codex_file(&folder, NOW - 1);
    let expected = credentials::load(Agent::Codex, &path)
        .unwrap()
        .unwrap()
        .owner;
    let fake = Fake::answering(200, CODEX_BODY);
    let outcome = read_using(
        Agent::Codex,
        Ok(Some(path)),
        NOW,
        &AtomicBool::new(false),
        &fake,
    );
    assert_eq!(outcome.owner, Some(expected));
    assert_eq!(outcome.result.err(), Some(Problem::SignIn));
    assert!(fake.asked.borrow().is_empty());
}

#[test]
fn revocation_before_the_worker_runs_reads_no_file_and_sends_no_request() {
    let fake = Fake::answering(200, CODEX_BODY);
    let outcome = read_using(
        Agent::Codex,
        Ok(Some(PathBuf::from("unopened-fixture"))),
        NOW,
        &AtomicBool::new(true),
        &fake,
    );
    assert_eq!(outcome.owner, None);
    assert!(fake.asked.borrow().is_empty());
}

#[test]
fn retry_after_decodes_seconds_and_all_standard_http_date_forms() {
    use std::time::{Duration, UNIX_EPOCH};
    let now = UNIX_EPOCH + Duration::from_secs(784_111_776);
    assert_eq!(http::retry_after("7200", now), Some(7200));
    assert_eq!(
        http::retry_after("18446744073709551615", now),
        Some(u64::MAX)
    );
    for date in [
        "Sun, 06 Nov 1994 10:49:37 GMT",
        "Sunday, 06-Nov-94 10:49:37 GMT",
        "Sun Nov  6 10:49:37 1994",
    ] {
        assert_eq!(http::retry_after(date, now), Some(7201), "{date}");
    }
    assert_eq!(
        http::retry_after(
            "Sun, 06 Nov 1994 08:49:37 GMT",
            now + Duration::from_millis(1500)
        ),
        Some(0)
    );
    assert_eq!(
        http::retry_after(
            "Sun, 06 Nov 1994 10:49:37 GMT",
            now + Duration::from_millis(500)
        ),
        Some(7201),
        "a fractional second cannot shorten the provider date"
    );
    assert_eq!(http::retry_after("-2", now), None);
    assert_eq!(http::retry_after("invalid", now), None);
}

fn wire_retry_after(value: String) -> (u16, Option<u64>, String) {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = [0; 4096];
        let mut received = Vec::new();
        while !received.windows(4).any(|part| part == b"\r\n\r\n") {
            let length = stream.read(&mut request).unwrap();
            assert!(length > 0);
            received.extend_from_slice(&request[..length]);
        }
        write!(stream, "HTTP/1.1 429 Too Many Requests\r\nRetry-After: {value}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}").unwrap();
    });
    let answer = Https
        .get(&format!("http://{address}/fixture"), &[])
        .unwrap();
    server.join().unwrap();
    answer
}

#[test]
fn the_real_transport_preserves_long_and_date_form_retry_after_headers() {
    use std::time::{Duration, SystemTime};
    let seconds = wire_retry_after("7200".into());
    assert_eq!((seconds.0, seconds.1), (429, Some(7200)));
    let date = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(10_800));
    let answer = wire_retry_after(date);
    assert_eq!(answer.0, 429);
    assert!(
        answer
            .1
            .is_some_and(|seconds| (10_790..=10_800).contains(&seconds))
    );
}

fn consent_frame(
    feeds: &mut Feeds,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> Vec<egui::Pos2> {
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 1200.0),
            )),
            events,
            ..Default::default()
        },
        |ui| feeds.show(ui),
    );
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text)
                if text.galley.text() == "Read the allowance with this sign-in" =>
            {
                Some(egui::Rect::from_min_size(text.pos, text.galley.size()).center())
            }
            _ => None,
        })
        .collect()
}

fn click_consent(feeds: &mut Feeds, ctx: &egui::Context, provider: usize) {
    let checkboxes = consent_frame(feeds, ctx, vec![]);
    assert_eq!(checkboxes.len(), 2, "both consent controls must be painted");
    let at = checkboxes[provider];
    for pressed in [true, false] {
        consent_frame(
            feeds,
            ctx,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
}

#[test]
fn visible_consent_controls_are_independent_forget_on_disable_and_restart_off() {
    use std::sync::{Arc, atomic::AtomicUsize};
    let ctx = egui::Context::default();
    let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
    struct PermissionFile(std::path::PathBuf);
    impl Drop for PermissionFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let file = PermissionFile(std::env::temp_dir().join(format!(
            "ivy-302-consent-control-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )));
    std::fs::write(&file.0, "# retain\n").unwrap();
    crate::usage::consent::save_path_for_test(&mut window.usage, file.0.clone());
    let claude_calls = Arc::new(AtomicUsize::new(0));
    let codex_calls = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&claude_calls);
    window.usage.oauth.claude.stub_without_consent(move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        Outcome::from_test_result(Ok(Some(parse_claude(CLAUDE_BODY, NOW).unwrap())))
    });
    let calls = Arc::clone(&codex_calls);
    window.usage.oauth.codex.stub_without_consent(move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        Outcome::from_test_result(Ok(Some(parse_codex(CODEX_BODY, NOW).unwrap())))
    });
    let now = Instant::now();
    window.usage.oauth.begin_pass(&ctx, now);
    assert_eq!(window.usage.oauth.claude.source(NOW), None);
    assert_eq!(window.usage.oauth.codex.source(NOW), None);
    assert_eq!(claude_calls.load(Ordering::SeqCst), 0);
    assert_eq!(codex_calls.load(Ordering::SeqCst), 0);

    click_consent(&mut window.usage.oauth, &ctx, 0);
    window.usage.oauth.begin_pass(&ctx, now);
    window.usage.oauth.claude.complete_worker_at_for_test(now);
    assert!(matches!(
        window.usage.oauth.claude.source(NOW),
        Some(Source::Read(_))
    ));
    assert_eq!(window.usage.oauth.codex.source(NOW), None);
    assert_eq!(claude_calls.load(Ordering::SeqCst), 1);
    assert_eq!(codex_calls.load(Ordering::SeqCst), 0);

    click_consent(&mut window.usage.oauth, &ctx, 1);
    crate::usage::consent::requested(&mut window);
    window.usage.oauth.begin_pass(&ctx, now);
    window.usage.oauth.codex.complete_worker_at_for_test(now);
    assert_eq!(claude_calls.load(Ordering::SeqCst), 1);
    assert_eq!(codex_calls.load(Ordering::SeqCst), 1);
    window.usage.open_for_test();
    window.usage.close(&ctx);
    assert!(matches!(
        window.usage.oauth.claude.source(NOW),
        Some(Source::Read(_))
    ));
    assert!(matches!(
        window.usage.oauth.codex.source(NOW),
        Some(Source::Read(_))
    ));

    click_consent(&mut window.usage.oauth, &ctx, 0);
    assert_eq!(
        window.usage.oauth.claude.source(NOW),
        None,
        "off forgets immediately"
    );
    assert!(matches!(
        window.usage.oauth.codex.source(NOW),
        Some(Source::Read(_))
    ));
    click_consent(&mut window.usage.oauth, &ctx, 0);
    assert!(
        matches!(
            window.usage.oauth.claude.source(NOW),
            Some(Source::Waiting(_))
        ),
        "re-enabling must not restore the forgotten figure"
    );
    click_consent(&mut window.usage.oauth, &ctx, 0);
    click_consent(&mut window.usage.oauth, &ctx, 1);
    crate::usage::consent::requested(&mut window);
    assert_eq!(
        window.usage.oauth.codex.source(NOW),
        None,
        "off forgets immediately"
    );
    window
        .usage
        .oauth
        .begin_pass(&ctx, now + Duration::from_secs(3600));
    assert_eq!(claude_calls.load(Ordering::SeqCst), 1);
    assert_eq!(codex_calls.load(Ordering::SeqCst), 1);

    let saved = std::fs::read_to_string(&file.0).unwrap();
    assert!(saved.contains("# retain"));
    assert!(
        !crate::settings::interpret(&saved)
            .unwrap()
            .0
            .usage
            .codex_sign_in
    );
    let reopened = crate::usage::View::default();
    assert_eq!(reopened.oauth.claude.source(NOW), None);
    assert_eq!(reopened.oauth.codex.source(NOW), None);
}

#[test]
fn measured_frames_do_not_admit_enabled_oauth_workers() {
    use std::sync::{Arc, atomic::AtomicUsize};
    let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
    let ctx = egui::Context::default();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    window.usage.oauth.codex.stub_outcome(move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        Outcome::from_test_result(Ok(Some(parse_codex(CODEX_BODY, NOW).unwrap())))
    });
    let frame = |window: &mut crate::Window| {
        let mut output = ctx.run_ui(Default::default(), |ui| {
            crate::usage::begin_pass(window, ui);
        });
        output.textures_delta.clear();
    };
    let now = Instant::now();
    frame(&mut window);
    window
        .usage
        .oauth
        .codex
        .complete_worker_at_for_test(now - Duration::from_secs(301));
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "normal frame launches a read"
    );

    window.usage.measuring = true;
    frame(&mut window);
    // Drain an accidentally admitted real worker so the count assertion cannot race its start.
    if window.usage.oauth.codex.due_for_test(now).is_none() {
        window.usage.oauth.codex.complete_worker_at_for_test(now);
    }
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "a measured frame must not launch the enabled OAuth worker"
    );

    window.usage.measuring = false;
    frame(&mut window);
    window.usage.oauth.codex.complete_worker_at_for_test(now);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "the due read was preserved"
    );
}
