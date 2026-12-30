//! An agent running inside the app: a pseudo-terminal and the screen model the view draws from.

use crate::host::{self, HostLaunch};
use crate::paths;
use rune::{Color, Key, Mods};
use std::io::Write;
use std::net::Shutdown;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Lines kept above the screen. Kept modest so memory and redraws stay light.
const SCROLLBACK: usize = 1000;
/// Two Escape presses within this window count as a double press.
const DOUBLE_ESCAPE_WINDOW: Duration = Duration::from_millis(500);
/// Ctrl+U: deletes the input line. Sent on a double Escape to clear the agent's input.
const CLEAR_INPUT: &[u8] = b"\x15";

/// Bracketed paste markers. An agent that turns bracketed paste on (Claude Code does)
/// receives a paste as one block and can fold a large paste into a placeholder.
const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

/// A (row, column) position on the visible screen.
pub type Pos = (u16, u16);
/// Selection endpoints: where the drag started and where it is now.
pub type Selection = (Pos, Pos);

/// The 16 ANSI colors, matching common dark terminal palettes.
const ANSI: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 49, 49),
    (13, 188, 121),
    (229, 229, 16),
    (36, 114, 200),
    (188, 63, 188),
    (17, 168, 205),
    (229, 229, 229),
    (102, 102, 102),
    (241, 76, 76),
    (35, 209, 139),
    (245, 245, 67),
    (59, 142, 234),
    (214, 112, 214),
    (41, 184, 219),
    (255, 255, 255),
];

pub struct EmbeddedTerminal {
    screen: Arc<Mutex<vt100::Parser>>,
    /// Encoded frames for the host. A writer thread drains this so large pastes never block the UI.
    input: Sender<Vec<u8>>,
    exited: Arc<AtomicBool>,
    /// Set when new output has been read, so the window knows to redraw.
    dirty: Arc<AtomicBool>,
    rows: u16,
    cols: u16,
    selection: Option<Selection>,
    /// Lines scrolled back from the live bottom. 0 means the view follows the agent.
    scroll: usize,
    /// Fractional wheel movement not yet worth a whole line.
    scroll_acc: f32,
    /// When the last Escape arrived, for detecting a double press.
    last_escape: Option<Instant>,
}

impl EmbeddedTerminal {
    /// Starts `program` in a pseudo-terminal of the given size, inside `cwd`.
    pub fn spawn(
        key: &str,
        program: &str,
        args: &[String],
        cwd: &str,
        env: &[(String, String)],
        rows: u16,
        cols: u16,
    ) -> Result<Self, String> {
        let launch = HostLaunch {
            program: program.to_string(),
            args: args.to_vec(),
            cwd: cwd.to_string(),
            env: env.to_vec(),
            rows,
            cols,
        };
        let stream = host::attach_or_start(key, &launch)?;
        let mut reader = stream.try_clone().map_err(|e| e.to_string())?;
        let mut writer = stream.try_clone().map_err(|e| e.to_string())?;

        let (input, queued) = mpsc::channel::<Vec<u8>>();
        // The host resizes the agent to this window, so a reattached agent matches it.
        let _ = input.send(host::resize_frame(rows, cols));
        thread::spawn(move || {
            for frame in queued {
                if writer.write_all(&frame).is_err() {
                    break;
                }
            }
            // Closing the socket also ends the reader. The agent keeps running in its host.
            let _ = writer.shutdown(Shutdown::Both);
        });

        let screen = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, SCROLLBACK)));
        let exited = Arc::new(AtomicBool::new(false));
        let dirty = Arc::new(AtomicBool::new(false));
        let (reader_screen, reader_exited, reader_dirty) =
            (Arc::clone(&screen), Arc::clone(&exited), Arc::clone(&dirty));
        thread::spawn(move || {
            // EXIT, a closed socket, or an unexpected frame all end the session.
            while let Ok((kind, payload)) = host::read_frame(&mut reader) {
                if kind != host::OUTPUT {
                    break;
                }
                if let Ok(mut parser) = reader_screen.lock() {
                    parser.process(&payload);
                }
                reader_dirty.store(true, Ordering::SeqCst);
            }
            reader_exited.store(true, Ordering::SeqCst);
            reader_dirty.store(true, Ordering::SeqCst);
        });

        Ok(Self {
            screen,
            input,
            exited,
            dirty,
            rows,
            cols,
            selection: None,
            scroll: 0,
            scroll_acc: 0.0,
            last_escape: None,
        })
    }

    /// The screen size as (rows, cols).
    pub fn size(&self) -> (u16, u16) {
        (self.rows, self.cols)
    }

    pub fn exited(&self) -> bool {
        self.exited.load(Ordering::SeqCst)
    }

    /// True once after new output or an exit, so the caller can redraw only when something changed.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::SeqCst)
    }

    /// Ends the agent process. Used when the user closes the tab.
    pub fn terminate(&mut self) {
        let _ = self.input.send(host::frame(host::KILL, &[]));
    }

    /// Writes raw bytes to the agent. No scroll reset or other handling.
    pub(crate) fn send(&self, bytes: Vec<u8>) {
        let _ = self.input.send(host::frame(host::INPUT, &bytes));
    }

    /// Sizes the pseudo-terminal and the screen model to `rows` by `cols`. Does nothing when unchanged.
    pub fn resize(&mut self, rows: u16, cols: u16) {
        if rows == 0 || cols == 0 || (rows, cols) == (self.rows, self.cols) {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        let _ = self.input.send(host::resize_frame(rows, cols));
        if let Ok(mut parser) = self.screen.lock() {
            parser.set_size(rows, cols);
        }
    }

    /// Runs `f` on the visible screen. None when the screen lock is poisoned.
    pub fn with_screen<T>(&self, f: impl FnOnce(&vt100::Screen) -> T) -> Option<T> {
        let parser = self.screen.lock().ok()?;
        Some(f(parser.screen()))
    }

    /// Lines the view is scrolled back from the live bottom. 0 follows the agent.
    pub fn scroll(&self) -> usize {
        self.scroll
    }

    /// The current selection, if any, with its start before its end.
    pub fn selection(&self) -> Option<Selection> {
        self.selection.map(|(a, b)| if a <= b { (a, b) } else { (b, a) })
    }

    /// Moves the view to `lines` above the bottom. The parser clamps it to the history it has.
    fn set_scroll(&mut self, lines: usize) {
        let before = self.scroll;
        if let Ok(mut parser) = self.screen.lock() {
            parser.set_scrollback(lines);
            self.scroll = parser.screen().scrollback();
        }
        if self.scroll != before {
            // The text under a selection changed when the view moved, so the selection is stale.
            self.selection = None;
        }
    }

    /// Mouse wheel: `dy` is the wheel movement in points, positive for scrolling up into older output.
    pub fn wheel(&mut self, dy: f32, line_h: f32) {
        if dy == 0.0 {
            return;
        }
        self.scroll_acc += dy / line_h;
        let lines = self.scroll_acc.trunc();
        if lines != 0.0 {
            self.scroll_acc -= lines;
            let target = (self.scroll as f32 + lines).max(0.0) as usize;
            self.set_scroll(target);
        }
    }

    /// Starts a selection at `pos`. A plain click (no drag) clears it on release.
    pub fn select_start(&mut self, pos: Pos) {
        self.selection = Some((pos, pos));
    }

    /// Extends the selection to `pos`, keeping its start.
    pub fn select_to(&mut self, pos: Pos) {
        if let Some((anchor, _)) = self.selection {
            self.selection = Some((anchor, pos));
        }
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    /// The selected text, or None when nothing is selected. Clears the selection.
    pub fn take_selection_text(&mut self) -> Option<String> {
        let sel = self.selection.take()?;
        let text = self.selected_text(sel);
        (!text.is_empty()).then_some(text)
    }

    /// The text inside a selection. Each line has its trailing spaces removed.
    fn selected_text(&self, (start, end): Selection) -> String {
        self.with_screen(|screen| {
            let cols = screen.size().1;
            let mut out = String::new();
            for row in start.0..=end.0 {
                let from = if row == start.0 { start.1 } else { 0 };
                let to = if row == end.0 { end.1 } else { cols.saturating_sub(1) };
                let mut line = String::new();
                for col in from..=to {
                    let Some(cell) = screen.cell(row, col) else {
                        continue;
                    };
                    if cell.is_wide_continuation() {
                        continue;
                    }
                    let contents = cell.contents();
                    if contents.is_empty() {
                        line.push(' ');
                    } else {
                        line.push_str(&contents);
                    }
                }
                out.push_str(line.trim_end());
                if row != end.0 {
                    out.push('\n');
                }
            }
            out
        })
        .unwrap_or_default()
    }

    /// Pastes the clipboard into the agent: an image as a PNG file path, otherwise its text.
    pub fn paste_from_clipboard(&mut self) -> Result<(), String> {
        if self.paste_clipboard_image()? {
            return Ok(());
        }
        let text = arboard::Clipboard::new()
            .and_then(|mut clip| clip.get_text())
            .unwrap_or_default();
        self.paste_text(&text);
        Ok(())
    }

    /// Saves a clipboard image as a PNG file and pastes its path. Claude Code attaches an image
    /// when it receives an image path, as it does for a dropped file. False when the clipboard
    /// holds no image.
    pub fn paste_clipboard_image(&mut self) -> Result<bool, String> {
        let mut clip = arboard::Clipboard::new().map_err(|e| format!("Could not open the clipboard: {e}"))?;
        let image = match clip.get_image() {
            Ok(image) => image,
            Err(arboard::Error::ContentNotAvailable) => return Ok(false),
            Err(e) => return Err(format!("Could not read the clipboard image: {e}")),
        };
        let png = rune::image::encode_png_rgba8(image.width as u32, image.height as u32, &image.bytes)
            .map_err(|e| format!("Could not encode the clipboard image: {e}"))?;
        let dir = paths::app_dir().join("clipboard");
        std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let file = dir.join(format!("paste-{stamp}.png"));
        std::fs::write(&file, png).map_err(|e| format!("Could not save {}: {e}", file.display()))?;
        // A path with spaces is quoted, as a terminal quotes a dropped file. The trailing space
        // lets the user keep typing after the image.
        let path = file.display().to_string();
        let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
        self.paste_text(&format!("{path} "));
        Ok(true)
    }

    /// Sends pasted text the way a terminal does. If the agent has bracketed paste on,
    /// the text is wrapped in markers so the agent treats it as one paste, not typed keys.
    pub fn paste_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.set_scroll(0);
        let text = text.replace("\r\n", "\n");
        let bracketed = self.with_screen(|s| s.bracketed_paste()).unwrap_or(false);
        let bytes = if bracketed {
            // Strip any end marker inside the paste so it cannot end the paste early.
            let body = text.replace("\x1b[201~", "");
            let mut bytes = Vec::with_capacity(body.len() + PASTE_START.len() + PASTE_END.len());
            bytes.extend_from_slice(PASTE_START);
            bytes.extend_from_slice(body.as_bytes());
            bytes.extend_from_slice(PASTE_END);
            bytes
        } else {
            // Without bracketed paste, a newline is Enter, which terminals send as carriage return.
            text.replace('\n', "\r").into_bytes()
        };
        self.send(bytes);
    }

    /// The first Escape goes to the agent, since it may interrupt a turn. A second Escape
    /// within the window sends Ctrl+U instead, clearing the input line.
    fn escape(&mut self) {
        let now = Instant::now();
        let double = self
            .last_escape
            .is_some_and(|t| now.duration_since(t) <= DOUBLE_ESCAPE_WINDOW);
        if double {
            self.last_escape = None;
            self.send(CLEAR_INPUT.to_vec());
        } else {
            self.last_escape = Some(now);
            self.send(b"\x1b".to_vec());
        }
    }

    /// Types plain text into the agent. Typing jumps back to the live bottom, as in a normal terminal.
    pub fn type_text(&mut self, text: &str) {
        self.set_scroll(0);
        self.send(text.as_bytes().to_vec());
    }

    /// Sends a key the agent understands. Returns false for keys the terminal does not use,
    /// such as paste (handled by the caller) and Ctrl+V.
    pub fn key(&mut self, key: &Key, mods: Mods) -> bool {
        let chord = (mods.ctrl || mods.cmd) && !mods.alt;
        let bytes: &[u8] = match key {
            Key::Escape => {
                self.escape();
                return true;
            }
            Key::Text(text) if chord => {
                // Ctrl+letter arrives as text on some platforms; it means a control byte.
                let Some(byte) = control_byte(text) else {
                    return false;
                };
                self.set_scroll(0);
                self.send(vec![byte]);
                return true;
            }
            Key::Text(text) => {
                self.type_text(text);
                return true;
            }
            Key::Command(c) if chord => {
                if *c == 'v' {
                    return false;
                }
                let Some(byte) = control_byte(&c.to_string()) else {
                    return false;
                };
                self.set_scroll(0);
                self.send(vec![byte]);
                return true;
            }
            Key::Enter => b"\r",
            Key::Backspace => b"\x7f",
            Key::Tab if mods.shift => b"\x1b[Z",
            Key::Tab => b"\t",
            Key::Up => b"\x1b[A",
            Key::Down => b"\x1b[B",
            Key::Right => b"\x1b[C",
            Key::Left => b"\x1b[D",
            Key::Home => b"\x1b[H",
            Key::End => b"\x1b[F",
            Key::Delete => b"\x1b[3~",
            Key::PageUp => b"\x1b[5~",
            Key::PageDown => b"\x1b[6~",
            _ => return false,
        };
        self.set_scroll(0);
        self.send(bytes.to_vec());
        true
    }
}

/// The control byte for a single ASCII letter (Ctrl+C is 0x03). None for anything else.
fn control_byte(text: &str) -> Option<u8> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() || !c.is_ascii_alphabetic() {
        return None;
    }
    Some(c.to_ascii_uppercase() as u8 - b'A' + 1)
}

/// A terminal colour as a Rune colour. Unset colours take the given default.
pub fn to_color(color: vt100::Color, default: Color) -> Color {
    match color {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => Color::srgb_u8(r, g, b),
        vt100::Color::Idx(i) => indexed(i),
    }
}

/// xterm 256-color palette: 16 ANSI colors, a 6x6x6 cube, then a gray ramp.
fn indexed(i: u8) -> Color {
    match i {
        0..=15 => {
            let (r, g, b) = ANSI[i as usize];
            Color::srgb_u8(r, g, b)
        }
        16..=231 => {
            let n = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color::srgb_u8(level(n / 36), level((n / 6) % 6), level(n % 6))
        }
        232..=255 => {
            let g = 8 + (i - 232) * 10;
            Color::srgb_u8(g, g, g)
        }
    }
}
