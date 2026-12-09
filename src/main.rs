//! minicad: a small 2D drafting program.

mod app;
mod array;
mod block;
mod canvas;
mod commands;
mod coords;
mod corner;
mod dimension;
mod dimstyle;
mod drawing;
mod exact;
mod font;
mod geom;
mod hatch;
mod history;
mod intersect;
mod join;
mod layer;
mod leader;
mod linetype;
mod lineweight;
mod listing;
mod offset;
mod png;
mod props;
mod region;
mod render;
mod script;
mod sdl;
mod select;
mod snap;
mod split;
mod stroke;
mod text;
mod track;
mod trim;
mod view;
mod window;

use app::{App, Event};
use canvas::Canvas;
use commands::{Effect, LogKind};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use window::{Window, WindowEvent};

const USAGE: &str = "\
minicad - 2D drafting

Usage:
  minicad [options]                        open the window and draft
  minicad --script FILE [--shot OUT.png]   run the commands in FILE in the window, then exit

Options:
  --script FILE    type each line of FILE at the command line (see DESIGN.md for the format);
                   give it more than once to run several files one after another
  --shot OUT.png   with --script: save a picture of the window when the scripts have run
  --size WxH       window size in pixels (default 1280x800)
  --ui-scale N     size of the text, 1 to 4 (default 2)
  --help           show this

The command history is also printed to standard output. With --script the exit
status is 1 if any line of the script was refused.
Without a screen, run it under xvfb-run -a.";

struct Options {
    scripts: Vec<String>,
    shot: Option<String>,
    size: (usize, usize),
    ui_scale: i32,
}

fn parse_size(text: &str) -> Option<(usize, usize)> {
    let (w, h) = text.split_once(['x', 'X'])?;
    let (w, h) = (w.parse::<usize>().ok()?, h.parse::<usize>().ok()?);
    ((1..=16384).contains(&w) && (1..=16384).contains(&h)).then_some((w, h))
}

/// `Ok(None)` means help was asked for.
fn parse_options(args: &[String]) -> Result<Option<Options>, String> {
    let mut options = Options { scripts: Vec::new(), shot: None, size: (1280, 800), ui_scale: 2 };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value after it"));
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            "--script" => options.scripts.push(value()?.clone()),
            "--shot" => options.shot = Some(value()?.clone()),
            "--size" => {
                let text = value()?;
                options.size = parse_size(text).ok_or_else(|| format!("--size {text}: expected WIDTHxHEIGHT such as 1280x800"))?;
            }
            "--ui-scale" => {
                let text = value()?;
                options.ui_scale = text
                    .parse::<i32>()
                    .ok()
                    .filter(|n| (1..=4).contains(n))
                    .ok_or_else(|| format!("--ui-scale {text}: expected a whole number from 1 to 4"))?;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if options.shot.is_some() && options.scripts.is_empty() {
        return Err("--shot needs --script (in the window, type: snapshot FILE.png)".to_string());
    }
    Ok(Some(options))
}

/// The window together with the program state shown in it.
struct Session {
    window: Window,
    app: App,
    canvas: Canvas,
    /// Lines of the command history already printed.
    printed: usize,
    /// Lines of the history that were errors.
    errors: usize,
    quit: bool,
    /// The window no longer shows the current state.
    stale: bool,
}

impl Session {
    fn open(options: &Options) -> Result<Session, String> {
        let window = Window::open("minicad", options.size.0, options.size.1)
            .map_err(|e| format!("cannot open a window: {e}\nWithout a screen, run under xvfb-run -a."))?;
        let (w, h) = window.size();
        Ok(Session {
            window,
            app: App::new(w, h, options.ui_scale),
            canvas: Canvas::new(w, h),
            printed: 0,
            errors: 0,
            quit: false,
            stale: true,
        })
    }

    fn input(&mut self, event: Event) {
        if let Event::Resize { w, h } = event {
            self.canvas = Canvas::new(w, h);
        }
        let effects = self.app.handle(event);
        self.stale = true;
        for effect in effects {
            match effect {
                Effect::Quit => self.quit = true,
                Effect::Snapshot(path) => self.snapshot(&path),
            }
        }
    }

    fn window_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::Input(event) => self.input(event),
            WindowEvent::Exposed => self.stale = true,
            WindowEvent::CloseRequested => self.quit = true,
        }
    }

    /// Saves the window as it looks now, before the line reporting the save.
    fn snapshot(&mut self, path: &str) {
        render::render(&self.app, &mut self.canvas);
        match png::write(path, &self.canvas) {
            Ok(()) => self.app.commands.info(format!("Saved {path} ({}x{})", self.canvas.w, self.canvas.h)),
            Err(e) => self.app.commands.error(format!("Cannot save {path}: {e}")),
        }
        self.stale = true;
    }

    fn show(&mut self) -> Result<(), String> {
        render::render(&self.app, &mut self.canvas);
        self.window.present(&self.canvas)?;
        // Over the drawing area the crosshair is the pointer.
        self.window.show_cursor(self.app.mouse_in_drawing().is_none());
        self.stale = false;
        Ok(())
    }

    /// Prints history lines not printed yet; returns the new error lines.
    fn print_log(&mut self) -> Vec<String> {
        let mut errors = Vec::new();
        for line in &self.app.commands.log[self.printed..] {
            println!("{}", line.text);
            if line.kind == LogKind::Error {
                errors.push(line.text.clone());
            }
        }
        self.printed = self.app.commands.log.len();
        self.errors += errors.len();
        errors
    }
}

fn interactive(options: &Options) -> Result<ExitCode, String> {
    let mut session = Session::open(options)?;
    if !session.window.on_a_screen() {
        // Nothing could ever be typed, so the program would wait forever.
        return Err("no screen to open a window on.\nWithout a screen, use --script under xvfb-run -a.".to_string());
    }
    while !session.quit {
        if session.stale {
            session.show()?;
        }
        let mut next = session.window.wait_event(1000);
        while let Some(event) = next {
            session.window_event(event);
            next = session.window.poll_event();
        }
        session.print_log();
    }
    Ok(ExitCode::SUCCESS)
}

/// Plays one script file; false if the window was closed part-way.
fn play(session: &mut Session, path: &str, text: &str) -> Result<bool, String> {
    let mut shown = Instant::now();
    for (number, line) in text.lines().enumerate() {
        let report = |message: &str| eprintln!("{path}:{}: {message}", number + 1);
        match script::parse_line(line) {
            Ok(events) => events.into_iter().for_each(|event| session.input(event)),
            Err(message) => {
                session.errors += 1;
                report(&message);
            }
        }
        session.print_log().iter().for_each(|message| report(message));
        // Only the window itself is listened to: closing it stops the
        // script, and stray keys or mouse movement cannot change the result.
        while let Some(event) = session.window.poll_event() {
            match event {
                WindowEvent::Input(Event::Resize { w, h }) => session.input(Event::Resize { w, h }),
                WindowEvent::CloseRequested => session.quit = true,
                _ => {}
            }
        }
        if session.quit {
            return Ok(false);
        }
        if shown.elapsed() > Duration::from_millis(30) {
            session.show()?;
            shown = Instant::now();
        }
    }
    Ok(true)
}

fn scripted(options: &Options) -> Result<ExitCode, String> {
    // Every file is read before the window opens, so a wrong name costs nothing.
    let mut texts = Vec::new();
    for path in &options.scripts {
        texts.push(std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?);
    }
    let mut session = Session::open(options)?;
    session.show()?;
    for (path, text) in options.scripts.iter().zip(&texts) {
        if !play(&mut session, path, text)? {
            break;
        }
    }
    session.show()?;
    if let Some(shot) = &options.shot {
        session.snapshot(shot);
        session.print_log().iter().for_each(|message| eprintln!("{message}"));
    }
    Ok(if session.errors == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_options(&args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("minicad: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = if options.scripts.is_empty() { interactive(&options) } else { scripted(&options) };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("minicad: {message}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Result<Option<Options>, String> {
        parse_options(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn defaults_and_each_option() {
        let o = options(&[]).unwrap().unwrap();
        assert_eq!((o.scripts.len(), o.shot, o.size, o.ui_scale), (0, None, (1280, 800), 2));
        let o = options(&["--script", "a.cmd", "--shot", "b.png", "--size", "1000x700", "--ui-scale", "3"]).unwrap().unwrap();
        assert_eq!(o.scripts, ["a.cmd"]);
        assert_eq!(o.shot.as_deref(), Some("b.png"));
        assert_eq!((o.size, o.ui_scale), ((1000, 700), 3));
        assert!(options(&["--help"]).unwrap().is_none());
        let o = options(&["--script", "a.cmd", "--script", "b.cmd"]).unwrap().unwrap();
        assert_eq!(o.scripts, ["a.cmd", "b.cmd"], "several scripts run in the order given");
    }

    #[test]
    fn bad_options_are_refused() {
        for bad in [
            &["--script"][..],
            &["--shot", "x.png"],
            &["--size", "big"],
            &["--size", "0x100"],
            &["--size", "100"],
            &["--ui-scale", "0"],
            &["--ui-scale", "9"],
            &["--frobnicate"],
            &["drawing.dxf"],
        ] {
            assert!(options(bad).is_err(), "{bad:?}");
        }
    }
}
