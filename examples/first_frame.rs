//! Time from process start to the first frame on screen, for the
//! benchmarks in `tests/first-frame.sh` (run it in a private Xvfb).
//!
//!     first_frame [--stdin FILE | --stream N] [--key KEYSYM] -- COMMAND...
//!
//! Prints the milliseconds from spawning COMMAND to the first damage of its
//! top-level window (the frame really drawn, not only the window mapped).
//! `--stdin FILE` gives the command a file as standard input; `--stream N`
//! writes N lines through a pipe while it starts. `--key KEYSYM` then waits
//! for the input to settle, types the key with XTEST and also prints the
//! milliseconds to the frame that answers it.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::damage::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, EventMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let split = args
        .iter()
        .position(|a| a == "--")
        .ok_or("usage: first_frame [--stdin FILE|--stream N] [--key KEYSYM] -- COMMAND...")?;
    let (opts, command) = (&args[..split], &args[split + 1..]);
    let mut stdin_file = None;
    let mut stream = None;
    let mut key = None;
    let mut i = 0;
    while i < opts.len() {
        match opts[i].as_str() {
            "--stdin" => stdin_file = opts.get(i + 1).cloned(),
            "--stream" => stream = opts.get(i + 1).and_then(|n| n.parse::<usize>().ok()),
            "--key" => {
                key = opts
                    .get(i + 1)
                    .and_then(|k| u32::from_str_radix(k.trim_start_matches("0x"), 16).ok())
            }
            other => return Err(format!("unknown option {other}").into()),
        }
        i += 2;
    }
    let (c, screen) = x11rb::connect(None)?;
    let root = c.setup().roots[screen].root;
    c.damage_query_version(1, 1)?.reply()?;
    c.change_window_attributes(
        root,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
    )?;
    c.sync()?;
    let mut cmd = Command::new(&command[0]);
    cmd.args(&command[1..]).stdout(Stdio::null());
    if let Some(file) = &stdin_file {
        cmd.stdin(std::fs::File::open(file)?);
    } else if stream.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let start = Instant::now();
    let mut child = cmd.spawn()?;
    let writer = stream.map(|n| {
        let mut pipe = child.stdin.take().expect("piped stdin");
        std::thread::spawn(move || {
            let mut text = String::new();
            for i in 0..n {
                text.push_str(&format!("line {i} of the streamed benchmark input\n"));
                if text.len() > 64 * 1024 {
                    if pipe.write_all(text.as_bytes()).is_err() {
                        return;
                    }
                    text.clear();
                }
            }
            let _ = pipe.write_all(text.as_bytes());
        })
    });
    let deadline = start + Duration::from_secs(5);
    let mut watched = None;
    let first = loop {
        if Instant::now() > deadline {
            let _ = child.kill();
            return Err("no frame within 5 s".into());
        }
        let Some(event) = c.poll_for_event()? else {
            std::thread::sleep(Duration::from_micros(100));
            continue;
        };
        match event {
            Event::CreateNotify(e) if e.parent == root && watched.is_none() => {
                let id = c.generate_id()?;
                c.damage_create(id, e.window, damage::ReportLevel::NON_EMPTY)?;
                c.flush()?;
                watched = Some(id);
            }
            Event::DamageNotify(e) if Some(e.damage) == watched => break start.elapsed(),
            _ => {}
        }
    };
    print!("{:.2}", first.as_secs_f64() * 1000.0);
    if let (Some(sym), Some(damage)) = (key, watched) {
        // Let the input arrive and the window settle, then type.
        std::thread::sleep(Duration::from_millis(1500));
        c.damage_subtract(damage, 0u32, 0u32)?;
        c.sync()?;
        while c.poll_for_event()?.is_some() {}
        let code = keycode(&c, sym)?;
        let typed = Instant::now();
        c.xtest_fake_input(KEY_PRESS_EVENT, code, 0, root, 0, 0, 0)?;
        c.xtest_fake_input(KEY_RELEASE_EVENT, code, 0, root, 0, 0, 0)?;
        c.flush()?;
        let answered = loop {
            if typed.elapsed() > Duration::from_secs(5) {
                break None;
            }
            match c.poll_for_event()? {
                Some(Event::DamageNotify(e)) if e.damage == damage => break Some(typed.elapsed()),
                Some(_) => {}
                None => std::thread::sleep(Duration::from_micros(100)),
            }
        };
        match answered {
            Some(t) => print!(" {:.2}", t.as_secs_f64() * 1000.0),
            None => print!(" none"),
        }
    }
    println!();
    let _ = child.kill();
    let _ = child.wait();
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    Ok(())
}

fn keycode(c: &impl Connection, sym: u32) -> Result<u8> {
    let setup = c.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let map = c.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let per = usize::from(map.keysyms_per_keycode);
    map.keysyms
        .chunks(per)
        .position(|syms| syms.first() == Some(&sym))
        .map(|i| min + i as u8)
        .ok_or_else(|| format!("no key for keysym {sym:#x}").into())
}
