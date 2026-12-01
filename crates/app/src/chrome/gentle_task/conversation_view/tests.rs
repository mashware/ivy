#![cfg(test)]
use super::*;
use egui::{Event as Input, Pos2};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    time::{Duration, Instant},
};

fn frame(window: &mut Window, ctx: &egui::Context, events: Vec<Input>) -> Vec<(String, Pos2)> {
    let mut host = eframe::Frame::_new_kittest();
    eframe::App::logic(window, ctx, &mut host);
    let output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(1400., 950.),
            )),
            events,
            ..Default::default()
        },
        |ui| eframe::App::ui(window, ui, &mut host),
    );
    let labels = output
        .shapes
        .iter()
        .filter_map(|shape| {
            let egui::epaint::Shape::Text(text) = &shape.shape else {
                return None;
            };
            let pos = text.pos + text.galley.rect.center().to_vec2();
            shape
                .clip_rect
                .contains(pos)
                .then(|| (text.galley.job.text.clone(), pos))
        })
        .collect();
    output.drop_without_applying_deltas();
    labels
}

fn wait(window: &mut Window, ctx: &egui::Context, label: &str) -> Vec<(String, Pos2)> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let labels = frame(window, ctx, vec![]);
        if labels.iter().any(|(s, _)| s.contains(label)) {
            return labels;
        }
        assert!(Instant::now() < deadline, "missing {label}: {labels:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn point(labels: &[(String, Pos2)], label: &str) -> Pos2 {
    labels
        .iter()
        .find(|(s, _)| s.contains(label))
        .unwrap_or_else(|| panic!("missing {label}: {labels:?}"))
        .1
}

fn click(window: &mut Window, ctx: &egui::Context, pos: Pos2) {
    frame(window, ctx, vec![Input::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            window,
            ctx,
            vec![Input::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }],
        );
    }
}

fn task(session: Session, directory: PathBuf) -> Task {
    Task {
        project: Default::default(),
        review: None,
        display: session.display(),
        transcript: Default::default(),
        snapshot: Default::default(),
        history_view: Default::default(),
        directory,
        session: Some(session),
        dialogs: vec![],
        issue: None,
        helpers: None,
        initial_handled: false,
        failed: false,
        closed_by_user: false,
        turn: Turn::Working,
        follow_up: String::new(),
        awaiting_prompt_receipt: false,
    }
}

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const REVIEW_RECEIVER: &str = r#"#!/usr/bin/env python3
import json, pathlib, sys, threading, time
send_lock=threading.Lock()
def send(v):
 with send_lock: print(json.dumps(v),flush=True)
def reply(v, data):
 inner=dict(schema='gentle-shell.desktop-rpc/v1',kind='response',requestId=v['id'],ok=True,data=data)
 send(dict(type='extension_ui_request',method='setWidget',widgetKey='gentle-desktop-rpc',widgetLines=[json.dumps(inner)]))
def accepted(v):
 send(dict(type='response',id=v['id'],command='prompt',success=True,data={}))
first=json.loads(sys.stdin.readline())
accepted(first)
send(dict(type='agent_settled',aborted=False))
if first['message']=='session-b':
 send(dict(type='extension_ui_request',id='b-question',method='select',title='Question B',options=['Answer B']))
def delayed(v):
 while not pathlib.Path('ack').exists(): time.sleep(.005)
 accepted(v)
 send(dict(type='agent_settled',aborted=False))
for line in sys.stdin:
 v=json.loads(line)
 if v['type']=='get_commands':
  send(dict(type='response',id=v['id'],command='get_commands',success=True,data=dict(commands=[dict(name='gentle:desktop',source='extension')])))
 elif v['type']=='extension_ui_response':
  pathlib.Path('answer').write_text(v.get('value',''))
 elif v['type']=='prompt' and v['message'].startswith('/gentle:desktop '):
  accepted(v)
  req=json.loads(v['message'].split(' ',1)[1]); method=req['method']
  if method=='capabilities': data=dict(methods=['get_changes','get_change_diff','get_snapshot'])
  elif method=='get_changes': data=dict(roots=[dict(id='same-root',label='same')],files=[dict(root='same-root',path='notes.txt',status='modified',added=2,deleted=2)],truncated=False)
  elif method=='get_change_diff':
   pathlib.Path('diff-request').write_text(json.dumps(req['params']))
   data=dict(root='same-root',path='notes.txt',diff='diff --git a/notes.txt b/notes.txt\n--- a/notes.txt\n+++ b/notes.txt\n@@ -1 +1 @@\n-old first\n+new first\n@@ -20 +20 @@\n-old second\n+new second\n',truncated=False)
  else: data={}
  reply(v,data)
 elif v['type']=='prompt':
  pathlib.Path('feedback').write_text(v['message'])
  threading.Thread(target=delayed,args=(v,),daemon=True).start()
"#;

#[test]
fn native_transcript_composer_and_neighbor_console_own_their_input_under_flood() {
    let root = Fixture(std::env::temp_dir().join(format!(
        "ivy-native-frame-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    fs::create_dir_all(&root.0).unwrap();
    let exe = root.0.join("client");
    fs::write(&exe, r#"#!/usr/bin/env python3
import json, pathlib, sys, time
send=lambda v: print(json.dumps(v),flush=True)
prompt=json.loads(sys.stdin.readline())
send(dict(type="response",id=prompt["id"],command="prompt",success=True,data={}))
if prompt["message"]=="noisy":
 for i in range(640):
  send(dict(type="message_update",assistantMessageEvent=dict(type="text_delta",contentIndex=0,delta="x"*4096)))
 send(dict(type="extension_ui_request",id="same",method="select",title="Noisy question",options=["Answer noisy"]))
else:
 send(dict(type="message_end",message=dict(role="assistant",content=[dict(type="text",text="Visible assistant reply")],stopReason="stop")))
 send(dict(type="agent_settled",aborted=False))
for line in sys.stdin:
 v=json.loads(line)
 if v["type"]=="prompt":
  pathlib.Path("follow-up").write_text(v["message"])
  send(dict(type="response",id=v["id"],command="prompt",success=True,data={}))
  send(dict(type="agent_settled",aborted=False))
 elif v["type"]=="extension_ui_response":
  pathlib.Path("answer").write_text(v["value"])
  send(dict(type="agent_settled",aborted=False))
 elif v["type"]=="get_commands":
  if prompt["message"]=="quiet":
   pathlib.Path("helpers-requested").touch()
   while not pathlib.Path("release-helpers").exists(): time.sleep(.005)
  send(dict(type="response",id=v["id"],command="get_commands",success=True,data=dict(commands=[])))
"#).unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["quiet", "noisy", "peer"] {
        fs::create_dir(root.0.join(name)).unwrap();
    }
    let receiver = root.0.join("console-bytes");
    let shell = format!("stty raw -echo; cat > '{}'", receiver.display());
    let mut window = crate::tests::window_of_tabs([[shell.as_str(), "sleep 120"]]);
    let ctx = egui::Context::default();
    window.chrome.enable();
    window.gentle_enabled = true;
    let start = |name: &str| {
        Session::start(exe.clone(), root.0.join(name), name.into(), Arc::new(|| {})).unwrap()
    };
    window
        .chrome
        .gentle_task
        .sessions
        .insert(1, task(start("quiet"), root.0.join("quiet")));
    window
        .chrome
        .gentle_task
        .sessions
        .insert(2, task(start("noisy"), root.0.join("noisy")));
    window.chrome.gentle_task.selected_conversation = Some(1);
    let labels = wait(&mut window, &ctx, "Visible assistant reply");
    assert!(
        labels.iter().any(|(s, _)| s == "quiet"),
        "initial submitted user text must be visible"
    );
    // Settle the selected client's layout before measuring pointer targets; do not
    // hold its helper request across the independently bounded flood checks.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.0.join("quiet/helpers-requested").exists() {
        frame(&mut window, &ctx, vec![]);
        assert!(
            Instant::now() < deadline,
            "quiet client never requested helpers"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(window.chrome.gentle_task.sessions[&1].helpers.is_none());
    fs::write(root.0.join("quiet/release-helpers"), "").unwrap();
    wait(&mut window, &ctx, "Helper list unavailable.");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !window.chrome.gentle_task.sessions[&2].transcript.gap
        || window.chrome.gentle_task.sessions[&2].dialogs.is_empty()
    {
        frame(&mut window, &ctx, vec![]);
        assert!(
            Instant::now() < deadline,
            "flood starved question or never evicted"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    // egui may repeat its UI closure without advancing the frame (D13).
    let peer = Session::start(
        exe.clone(),
        root.0.join("peer"),
        "noisy".into(),
        Arc::new(|| {}),
    )
    .unwrap();
    window
        .chrome
        .gentle_task
        .sessions
        .insert(3, task(peer, root.0.join("peer")));
    let deadline = Instant::now() + Duration::from_secs(10);
    while window.chrome.gentle_task.sessions[&3].dialogs.is_empty() {
        frame(&mut window, &ctx, vec![]);
        assert!(
            Instant::now() < deadline,
            "second flood never reached its question"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    for id in [2, 3] {
        window
            .chrome
            .gentle_task
            .sessions
            .get_mut(&id)
            .unwrap()
            .transcript = Default::default();
    }
    let retained_bytes = |window: &Window| -> usize {
        [2, 3]
            .into_iter()
            .flat_map(|id| &window.chrome.gentle_task.sessions[&id].transcript.rows)
            .map(|row| row.text.len() + transport::conversation::ROW_BYTES)
            .sum()
    };
    for _ in 0..2 {
        let before = retained_bytes(&window);
        let output = ctx.run_ui(Default::default(), |_| {
            for _ in 0..2 {
                super::super::poll(&mut window, &ctx);
            }
            let copied = retained_bytes(&window) - before;
            assert!(
                copied > 0 && copied <= transport::conversation::FRAME_BYTES,
                "repeated UI passes copied {copied} transcript bytes in one frame"
            );
        });
        output.drop_without_applying_deltas();
    }
    assert!(
        [2, 3]
            .into_iter()
            .all(|id| !window.chrome.gentle_task.sessions[&id]
                .transcript
                .rows
                .is_empty()),
        "a backlogged session received no transcript across frames"
    );
    window.chrome.gentle_task.sessions.remove(&3);
    // A transcript selection owns the press, movement and release outside its window.
    let labels = frame(&mut window, &ctx, vec![]);
    let text = point(&labels, "Visible assistant reply");
    frame(
        &mut window,
        &ctx,
        vec![
            Input::PointerMoved(text),
            Input::PointerButton {
                pos: text,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ],
    );
    let outside = egui::pos2(150., 650.);
    frame(&mut window, &ctx, vec![Input::PointerMoved(outside)]);
    frame(
        &mut window,
        &ctx,
        vec![Input::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }],
    );
    frame(
        &mut window,
        &ctx,
        vec![Input::Text("MUST_NOT_REACH_SHELL".into())],
    );
    assert_eq!(fs::read(&receiver).unwrap_or_default(), b"");
    let labels = wait(&mut window, &ctx, "Continue this conversation");
    click(
        &mut window,
        &ctx,
        point(&labels, "Continue this conversation"),
    );
    let labels = frame(
        &mut window,
        &ctx,
        vec![Input::Text("follow only quiet".into())],
    );
    assert_eq!(
        window.chrome.gentle_task.sessions[&1].follow_up,
        "follow only quiet"
    );
    assert!(window.chrome.gentle_task.sessions[&2].follow_up.is_empty());
    assert_eq!(fs::read(&receiver).unwrap_or_default(), b"");
    click(&mut window, &ctx, point(&labels, "Send follow-up"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.0.join("quiet/follow-up").exists() {
        frame(&mut window, &ctx, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        fs::read_to_string(root.0.join("quiet/follow-up")).unwrap(),
        "follow only quiet"
    );
    assert!(!root.0.join("noisy/follow-up").exists());
    // An uncovered console takes keyboard input while the conversation stays open.
    click(&mut window, &ctx, egui::pos2(150., 650.));
    frame(&mut window, &ctx, vec![Input::Text("N".into())]);
    let deadline = Instant::now() + Duration::from_secs(5);
    while fs::read(&receiver).unwrap_or_default() != b"N" {
        frame(&mut window, &ctx, vec![]);
        assert!(
            Instant::now() < deadline,
            "neighbor never received its byte"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(window.chrome.gentle_task.selected_conversation, Some(1));
    // A foreground summary keeps its pointer while the original console keeps the keys.
    window.headers = window.headers.integrated(true);
    crate::usage::fixture_codex_reading(&mut window.usage);
    for _ in 0..2 {
        frame(&mut window, &ctx, vec![]);
    }
    let area = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(1400., 950.));
    let slot = crate::chrome::strip(&window, area).chip.unwrap();
    let chip = crate::usage::chip_rect(&window.usage, slot);
    click(&mut window, &ctx, chip.center());
    let labels = frame(&mut window, &ctx, vec![]);
    assert!(labels.iter().any(|(text, _)| text == "Open AI usage"));
    let summary = crate::usage::chip_summary(&window.usage).unwrap();
    let native = window.chrome.gentle_task.conversation_rect.unwrap();
    let body = egui::Rect::from_min_max(
        native.min + egui::vec2(8., 45.),
        native.max - egui::vec2(8., 8.),
    );
    let overlap = body.intersect(summary.shrink(10.));
    assert!(
        overlap.is_positive(),
        "native body {body:?}, summary {summary:?}"
    );
    assert!(overlap.top() > crate::chrome::strip(&window, area).row.bottom());
    let focused = window.active().focus;
    let draft = window.chrome.gentle_task.sessions[&1].follow_up.clone();
    let labels = frame(
        &mut window,
        &ctx,
        vec![
            Input::PointerMoved(overlap.center()),
            Input::Text("SUMMARY_TEXT".into()),
            Input::ModifiersChanged(egui::Modifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            }),
            Input::Paste("_PASTE".into()),
            Input::ModifiersChanged(egui::Modifiers::NONE),
        ],
    );
    window
        .pane_called(focused)
        .unwrap()
        .pty
        .write(b"|SUMMARY_END|")
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let got = loop {
        let got = fs::read(&receiver).unwrap_or_default();
        if got.ends_with(b"|SUMMARY_END|") {
            break got;
        }
        assert!(
            Instant::now() < deadline,
            "summary input sentinel never arrived: {got:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    let summary_painted = labels.iter().any(|(text, _)| text == "Open AI usage");
    assert!(
        summary_painted && got == b"NSUMMARY_TEXT_PASTE|SUMMARY_END|",
        "summary_painted={summary_painted}, console input={:?}",
        String::from_utf8_lossy(&got)
    );
    assert_eq!(window.active().focus, focused);
    assert_eq!(window.chrome.gentle_task.sessions[&1].follow_up, draft);
    let uncovered = egui::pos2(body.left() + 10., body.bottom() - 10.);
    assert!(body.contains(uncovered) && !summary.contains(uncovered));
    let labels = frame(&mut window, &ctx, vec![Input::PointerMoved(uncovered)]);
    assert!(
        labels.iter().any(|(text, _)| text == "Open AI usage"),
        "ordinary conversation motion dismissed the non-modal summary"
    );
    let pressed = frame(
        &mut window,
        &ctx,
        vec![
            Input::PointerMoved(overlap.center()),
            Input::PointerButton {
                pos: overlap.center(),
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: Default::default(),
            },
            Input::Text("PRESS".into()),
        ],
    );
    let held = frame(
        &mut window,
        &ctx,
        vec![
            Input::PointerMoved(uncovered),
            Input::Text("HOLD".into()),
            Input::ModifiersChanged(egui::Modifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            }),
            Input::Paste("_HOLD_PASTE".into()),
            Input::ModifiersChanged(egui::Modifiers::NONE),
        ],
    );
    let released = frame(
        &mut window,
        &ctx,
        vec![
            Input::PointerButton {
                pos: uncovered,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: Default::default(),
            },
            Input::Text("RELEASE".into()),
            Input::ModifiersChanged(egui::Modifiers {
                ctrl: true,
                shift: true,
                ..Default::default()
            }),
            Input::Paste("_RELEASE_PASTE".into()),
            Input::ModifiersChanged(egui::Modifiers::NONE),
        ],
    );
    window
        .pane_called(focused)
        .unwrap()
        .pty
        .write(b"|CAPTURE_END|")
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let got = loop {
        let got = fs::read(&receiver).unwrap_or_default();
        if got.ends_with(b"|CAPTURE_END|") {
            break got;
        }
        assert!(
            Instant::now() < deadline,
            "captured summary input sentinel never arrived: {got:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    let painted = [&pressed, &held, &released]
        .map(|labels| labels.iter().any(|(text, _)| text == "Open AI usage"));
    assert!(
        painted == [true; 3]
            && got
                == b"NSUMMARY_TEXT_PASTE|SUMMARY_END|PRESSHOLD_HOLD_PASTERELEASE_RELEASE_PASTE|CAPTURE_END|",
        "summary paint per capture phase={painted:?}, console input={:?}",
        String::from_utf8_lossy(&got)
    );
    assert_eq!(window.active().focus, focused);
    assert_eq!(window.chrome.gentle_task.sessions[&1].follow_up, draft);
    crate::usage::close_summary(&mut window.usage);
    let labels = frame(&mut window, &ctx, vec![]);
    let title = point(&labels, "Gentle conversation");
    frame(&mut window, &ctx, vec![Input::PointerMoved(title)]);
    frame(
        &mut window,
        &ctx,
        vec![Input::PointerButton {
            pos: title,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }],
    );
    let moved = title - egui::vec2(0., 120.);
    frame(&mut window, &ctx, vec![Input::PointerMoved(moved)]);
    frame(
        &mut window,
        &ctx,
        vec![Input::PointerButton {
            pos: moved,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }],
    );
    let labels = frame(&mut window, &ctx, vec![]);
    let badge = point(&labels, "Gentle question");
    let native = window.chrome.gentle_task.conversation_rect.unwrap();
    assert!(
        native.top() <= 90.,
        "the window must cross the old badge position"
    );
    assert!(
        !native.contains(badge),
        "the question badge obscures the native conversation"
    );
    // The background question remains actionable through the existing modal route.
    let labels = frame(&mut window, &ctx, vec![]);
    click(&mut window, &ctx, point(&labels, "Gentle question"));
    let labels = wait(&mut window, &ctx, "Answer noisy");
    click(&mut window, &ctx, point(&labels, "Answer noisy"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.0.join("noisy/answer").exists() {
        frame(&mut window, &ctx, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!root.0.join("quiet/answer").exists());
    assert_eq!(
        fs::read_to_string(root.0.join("noisy/answer")).unwrap(),
        "Answer noisy"
    );
    println!(
        "native workload: 640 text deltas; 2621440 text bytes; cache gap=true; question reached and answered; neighbor received N and allowance-summary text/paste; follow-up isolated"
    );
    // Closing retains history and draft; explicit discard is the only removal.
    window
        .chrome
        .gentle_task
        .sessions
        .get_mut(&1)
        .unwrap()
        .follow_up = "keep draft".into();
    dispatch(
        &mut window.chrome.gentle_task,
        Some(view::Action::CloseSession(1)),
        &ctx,
    );
    let labels = wait(&mut window, &ctx, "Session closed · retained conversation");
    assert!(
        labels
            .iter()
            .any(|(s, _)| s.contains("Visible assistant reply"))
    );
    assert_eq!(
        window.chrome.gentle_task.sessions[&1].follow_up,
        "keep draft"
    );
    click(&mut window, &ctx, point(&labels, "Discard conversation"));
    assert!(!window.chrome.gentle_task.sessions.contains_key(&1));
    assert!(window.chrome.gentle_task.sessions.contains_key(&2));
    window
        .chrome
        .gentle_task
        .sessions
        .get_mut(&2)
        .unwrap()
        .receive(Event::Closed("Lost connection.".into()));
    window.chrome.gentle_task.selected_conversation = Some(2);
    let labels = wait(&mut window, &ctx, "Disconnected · retained conversation");
    assert!(
        !labels
            .iter()
            .any(|(s, _)| s.contains("Session closed · retained conversation"))
    );
}

#[test]
fn native_review_sends_only_to_its_owner_with_delayed_receipt() {
    let root = Fixture(std::env::temp_dir().join(format!(
        "ivy-review-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    )));
    fs::create_dir_all(&root.0).unwrap();
    let exe = root.0.join("client");
    fs::write(&exe, REVIEW_RECEIVER).unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
    for name in ["a", "b"] {
        fs::create_dir(root.0.join(name)).unwrap();
        assert!(
            std::process::Command::new("git")
                .args(["init", "-q"])
                .current_dir(root.0.join(name))
                .status()
                .unwrap()
                .success()
        );
    }
    let mut window = crate::tests::window_of_tabs([["sleep 120", "sleep 120"]]);
    let ctx = egui::Context::default();
    window.chrome.enable();
    window.gentle_enabled = true;
    for (id, name) in [(1, "a"), (2, "b")] {
        let directory = root.0.join(name);
        let session = Session::start(
            exe.clone(),
            directory.clone(),
            format!("session-{name}"),
            Arc::new(|| {}),
        )
        .unwrap();
        window
            .chrome
            .gentle_task
            .sessions
            .insert(id, task(session, directory));
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while window.chrome.gentle_task.sessions[&1].turn != Turn::Ready
        || window.chrome.gentle_task.sessions[&2].dialogs.is_empty()
    {
        frame(&mut window, &ctx, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    crate::sidebar::select(&mut window, crate::sidebar::Tool::Board);
    let labels = wait(&mut window, &ctx, "a");
    click(&mut window, &ctx, point(&labels, "Filter consoles"));
    frame(&mut window, &ctx, vec![Input::Text("#1".into())]);
    let labels = wait(&mut window, &ctx, "Open Gentle session #1");
    click(&mut window, &ctx, point(&labels, "Open Gentle session #1"));
    let labels = wait(&mut window, &ctx, "Review work");
    click(&mut window, &ctx, point(&labels, "Review work"));
    let labels = wait(&mut window, &ctx, "same / notes.txt");
    click(&mut window, &ctx, point(&labels, "same / notes.txt"));
    let labels = wait(&mut window, &ctx, "old first");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(
            &fs::read_to_string(root.0.join("a/diff-request")).unwrap()
        )
        .unwrap(),
        serde_json::json!({"root":"same-root","path":"notes.txt"})
    );
    assert!(!root.0.join("b/diff-request").exists());
    let first_position = point(&labels, "old first");
    let question = point(&labels, "Gentle question");
    click(&mut window, &ctx, question);
    let question = wait(&mut window, &ctx, "Answer B");
    click(&mut window, &ctx, point(&question, "Answer B"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.0.join("b/answer").exists() {
        frame(&mut window, &ctx, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        fs::read_to_string(root.0.join("b/answer")).unwrap(),
        "Answer B"
    );
    assert!(!root.0.join("a/answer").exists());
    let labels = wait(&mut window, &ctx, "old first");
    assert_eq!(point(&labels, "old first"), first_position);
    click(&mut window, &ctx, point(&labels, "old first"));
    let labels = wait(&mut window, &ctx, "Add comment");
    // The editor appears immediately above its Add comment button.
    let add = point(&labels, "Add comment");
    click(&mut window, &ctx, add - egui::vec2(80., 32.));
    frame(
        &mut window,
        &ctx,
        vec![Input::Text("Please revise A".into())],
    );
    click(&mut window, &ctx, add);
    let labels = wait(&mut window, &ctx, "Preview comments");
    click(&mut window, &ctx, point(&labels, "Preview comments"));
    wait(&mut window, &ctx, "Send to session");
    click(&mut window, &ctx, egui::pos2(1200., 600.));
    let labels = frame(&mut window, &ctx, vec![]);
    click(&mut window, &ctx, point(&labels, "Send to session"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.0.join("a/feedback").exists() {
        frame(&mut window, &ctx, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        fs::read_to_string(root.0.join("a/feedback"))
            .unwrap()
            .contains("Please revise A")
    );
    assert!(!root.0.join("b/feedback").exists());
    let labels = wait(&mut window, &ctx, "old second");
    frame(
        &mut window,
        &ctx,
        vec![Input::PointerMoved(point(&labels, "old second"))],
    );
    let labels = frame(&mut window, &ctx, vec![]);
    click(&mut window, &ctx, point(&labels, "old second"));
    let labels = wait(&mut window, &ctx, "Add comment");
    let add = point(&labels, "Add comment");
    click(&mut window, &ctx, add - egui::vec2(80., 32.));
    frame(&mut window, &ctx, vec![Input::Text("Later comment".into())]);
    click(&mut window, &ctx, add);
    fs::write(root.0.join("a/ack"), "").unwrap();
    let labels = wait(&mut window, &ctx, "Feedback accepted by the session");
    assert!(
        labels
            .iter()
            .any(|(label, _)| label.contains("Later comment")),
        "new comment must survive receipt: {labels:?}"
    );
    assert!(
        !fs::read_to_string(root.0.join("a/feedback"))
            .unwrap()
            .contains("Later comment")
    );
    fs::remove_file(root.0.join("a/ack")).unwrap();
    click(&mut window, &ctx, point(&labels, "Preview comments"));
    let labels = wait(&mut window, &ctx, "Send to session");
    click(&mut window, &ctx, point(&labels, "Send to session"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !fs::read_to_string(root.0.join("a/feedback"))
        .unwrap()
        .contains("Later comment")
    {
        frame(&mut window, &ctx, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    let sent = fs::read_to_string(root.0.join("a/feedback")).unwrap();
    let labels = wait(
        &mut window,
        &ctx,
        "Session unavailable; comments are retained.",
    );
    click(&mut window, &ctx, point(&labels, "Send to session"));
    assert_eq!(fs::read_to_string(root.0.join("a/feedback")).unwrap(), sent);
    assert!(!root.0.join("b/feedback").exists());
    let labels = frame(&mut window, &ctx, vec![]);
    click(&mut window, &ctx, point(&labels, "Close review"));
    let labels = wait(&mut window, &ctx, "Close session");
    click(&mut window, &ctx, point(&labels, "Close session"));
    let labels = wait(&mut window, &ctx, "Session closed · retained conversation");
    click(&mut window, &ctx, point(&labels, "Review work"));
    let labels = wait(&mut window, &ctx, "Later comment");
    assert!(
        labels.iter().any(|(s, _)| s.contains("Later comment")),
        "closed session lost feedback: {labels:?}"
    );
    if labels.iter().any(|(s, _)| s.contains("Send to session")) {
        click(&mut window, &ctx, point(&labels, "Send to session"));
    }
    assert_eq!(fs::read_to_string(root.0.join("a/feedback")).unwrap(), sent);
    assert!(!root.0.join("b/feedback").exists());
}
