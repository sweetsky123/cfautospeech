//! 发送线程。键盘鼠标模拟在后台执行，列表与选项通过共享快照读取。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arboard::Clipboard;
use eframe::egui;
use enigo::{Button, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use uuid::Uuid;

use crate::model::{Position, PostEnterClickMode, SendMode, TextInputMode};

#[derive(Clone, Debug)]
pub struct MessageInput {
    pub id: Uuid,
    pub text: String,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SettingsInput {
    pub send_mode: SendMode,
    pub loop_continuously: bool,
    pub interval_ms: u32,
    pub enter_delay_ms: u32,
    pub typing_interval_ms: u32,
    pub start_delay_ms: u32,
    pub loop_delay_ms: u32,
    pub random_suffix_enabled: bool,
    pub random_suffix_count: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct CursorInput {
    pub saved_position: Option<Position>,
    pub use_saved_position: bool,
    pub click_delay_ms: u32,
    pub click_before_enter: bool,
    pub post_enter_click_mode: PostEnterClickMode,
}

#[derive(Clone, Debug)]
pub struct SenderInput {
    pub workspace_id: Uuid,
    pub text_input_mode: TextInputMode,
    pub messages: Vec<MessageInput>,
    pub settings: SettingsInput,
    pub cursor: CursorInput,
    pub master_enabled: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum FinishReason {
    Stopped,
    Completed,
    CornerStop,
    Error,
}

pub enum SenderEvent {
    Sent {
        workspace_id: Uuid,
        message_id: Uuid,
        next_number: Option<usize>,
    },
    RoundCompleted,
    Next(Option<usize>),
    Finished {
        reason: FinishReason,
        message: Option<String>,
    },
}

pub struct SenderHandle {
    pub stop: Arc<AtomicBool>,
    pub events: Receiver<SenderEvent>,
    pub join: JoinHandle<()>,
}

pub fn spawn(shared: Arc<Mutex<SenderInput>>, ctx: egui::Context) -> std::io::Result<SenderHandle> {
    let stop = Arc::new(AtomicBool::new(false));
    let (events, receiver) = mpsc::channel();
    let thread_stop = Arc::clone(&stop);
    let join = std::thread::Builder::new()
        .name("sender".to_owned())
        .spawn(move || run(shared, events, thread_stop, ctx))?;
    Ok(SenderHandle {
        stop,
        events: receiver,
        join,
    })
}

fn run(
    shared: Arc<Mutex<SenderInput>>,
    events: Sender<SenderEvent>,
    stop: Arc<AtomicBool>,
    ctx: egui::Context,
) {
    let enigo = match Enigo::new(&Settings::default()) {
        Ok(enigo) => enigo,
        Err(error) => {
            tracing::error!(error = %error, "enigo_init_failed");
            let _ = events.send(SenderEvent::Finished {
                reason: FinishReason::Error,
                message: Some("输入模块初始化失败".to_owned()),
            });
            ctx.request_repaint();
            return;
        }
    };
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let mut runner = Runner {
        enigo,
        shared,
        stop,
        events,
        ctx,
        rng: Rng(seed | 1),
        last_suffix: String::new(),
    };
    // Give the hotkey modifiers time to be released before the first
    // synthetic keystroke, otherwise the hotkey's Ctrl-up can cancel a
    // clipboard paste.
    let _ = runner.wait(Duration::from_millis(200));
    let start_delay = runner.input().settings.start_delay_ms;
    if start_delay > 0 {
        match runner.wait(Duration::from_millis(u64::from(start_delay))) {
            WaitOutcome::Elapsed => {}
            WaitOutcome::Stopped => {
                let _ = runner.events.send(SenderEvent::Finished {
                    reason: FinishReason::Stopped,
                    message: None,
                });
                runner.ctx.request_repaint();
                return;
            }
            WaitOutcome::Corner => {
                let _ = runner.events.send(SenderEvent::Finished {
                    reason: FinishReason::CornerStop,
                    message: None,
                });
                runner.ctx.request_repaint();
                return;
            }
        }
    }
    let mode = runner.input().settings.send_mode;
    let result = match mode {
        SendMode::Sequential => runner.sequential(),
        SendMode::Random => runner.random(),
    };
    let (reason, message) = match result {
        Ok(reason) => (reason, None),
        Err(message) => {
            tracing::error!(message = %message, "sender_stopped_with_error");
            (FinishReason::Error, Some(message))
        }
    };
    let _ = runner
        .events
        .send(SenderEvent::Finished { reason, message });
    runner.ctx.request_repaint();
}

struct Runner {
    enigo: Enigo,
    shared: Arc<Mutex<SenderInput>>,
    stop: Arc<AtomicBool>,
    events: Sender<SenderEvent>,
    ctx: egui::Context,
    rng: Rng,
    last_suffix: String,
}

#[derive(Clone, Copy)]
enum WaitOutcome {
    Elapsed,
    Stopped,
    Corner,
}

enum SendOutcome {
    Sent,
    Stopped,
    Corner,
}

impl Runner {
    fn input(&self) -> SenderInput {
        match self.shared.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn emit(&self, event: SenderEvent) {
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }

    fn wait(&self, duration: Duration) -> WaitOutcome {
        let deadline = Instant::now() + duration;
        loop {
            if self.stopped() {
                return WaitOutcome::Stopped;
            }
            if self.cursor_at_corner() {
                return WaitOutcome::Corner;
            }
            let now = Instant::now();
            if now >= deadline {
                return WaitOutcome::Elapsed;
            }
            std::thread::sleep((deadline - now).min(Duration::from_millis(25)));
        }
    }

    fn cursor_at_corner(&self) -> bool {
        matches!(self.enigo.location(), Ok((x, y)) if x <= 4 && y <= 4)
    }

    fn sequential(&mut self) -> Result<FinishReason, String> {
        let mut last_id: Option<Uuid> = None;
        let mut last_index = 0usize;
        loop {
            if self.stopped() {
                return Ok(FinishReason::Stopped);
            }
            let input = self.input();
            if !input.master_enabled {
                return Ok(FinishReason::Stopped);
            }
            if !input.messages.iter().any(|message| message.enabled) {
                return Err("无已启用的消息".to_owned());
            }
            let start = match last_id {
                Some(id) => match input.messages.iter().position(|message| message.id == id) {
                    Some(index) => index + 1,
                    None => last_index.min(input.messages.len()),
                },
                None => 0,
            };
            let next = (start..input.messages.len()).find(|&index| input.messages[index].enabled);
            let index = match next {
                Some(index) => index,
                None => {
                    self.emit(SenderEvent::RoundCompleted);
                    if !input.settings.loop_continuously {
                        return Ok(FinishReason::Completed);
                    }
                    let loop_delay = self.input().settings.loop_delay_ms;
                    if loop_delay > 0 {
                        match self.wait(Duration::from_millis(u64::from(loop_delay))) {
                            WaitOutcome::Elapsed => {}
                            WaitOutcome::Stopped => return Ok(FinishReason::Stopped),
                            WaitOutcome::Corner => return Ok(FinishReason::CornerStop),
                        }
                    }
                    match input.messages.iter().position(|message| message.enabled) {
                        Some(index) => index,
                        None => return Ok(FinishReason::Completed),
                    }
                }
            };
            let message = &input.messages[index];
            let message_id = message.id;
            let text = message.text.clone();
            match self.send_one(
                &text,
                &input.cursor,
                input.settings.enter_delay_ms,
                input.settings.typing_interval_ms,
                input.text_input_mode,
                input.settings.random_suffix_enabled,
                input.settings.random_suffix_count,
            )? {
                SendOutcome::Sent => {}
                SendOutcome::Stopped => return Ok(FinishReason::Stopped),
                SendOutcome::Corner => return Ok(FinishReason::CornerStop),
            }
            last_id = Some(message_id);
            last_index = index;
            let next_number = next_number_after(&input, last_id, last_index);
            self.emit(SenderEvent::Sent {
                workspace_id: input.workspace_id,
                message_id,
                next_number,
            });
            self.emit(SenderEvent::Next(next_number));
            match self.wait(Duration::from_millis(u64::from(input.settings.interval_ms))) {
                WaitOutcome::Elapsed => {}
                WaitOutcome::Stopped => return Ok(FinishReason::Stopped),
                WaitOutcome::Corner => return Ok(FinishReason::CornerStop),
            }
        }
    }

    fn random(&mut self) -> Result<FinishReason, String> {
        let mut previous_last: Option<Uuid> = None;
        loop {
            if self.stopped() {
                return Ok(FinishReason::Stopped);
            }
            let input = self.input();
            if !input.master_enabled {
                return Ok(FinishReason::Stopped);
            }
            let mut order: Vec<Uuid> = input
                .messages
                .iter()
                .filter(|message| message.enabled)
                .map(|message| message.id)
                .collect();
            if order.is_empty() {
                return Err("无已启用的消息".to_owned());
            }
            self.shuffle(&mut order);
            if order.len() > 1 && Some(order[0]) == previous_last {
                order.swap(0, 1);
            }
            let mut last_sent: Option<Uuid> = None;
            for (position, id) in order.iter().enumerate() {
                if self.stopped() {
                    return Ok(FinishReason::Stopped);
                }
                let latest = self.input();
                if !latest.master_enabled {
                    return Ok(FinishReason::Stopped);
                }
                let Some(message) = latest
                    .messages
                    .iter()
                    .find(|message| message.id == *id && message.enabled)
                else {
                    continue;
                };
                let text = message.text.clone();
                match self.send_one(
                    &text,
                    &latest.cursor,
                    latest.settings.enter_delay_ms,
                    latest.settings.typing_interval_ms,
                    latest.text_input_mode,
                    latest.settings.random_suffix_enabled,
                    latest.settings.random_suffix_count,
                )? {
                    SendOutcome::Sent => {}
                    SendOutcome::Stopped => return Ok(FinishReason::Stopped),
                    SendOutcome::Corner => return Ok(FinishReason::CornerStop),
                }
                last_sent = Some(*id);
                let next_number = order[position + 1..]
                    .iter()
                    .find_map(|next_id| {
                        latest
                            .messages
                            .iter()
                            .position(|message| message.id == *next_id && message.enabled)
                    })
                    .map(|index| index + 1);
                self.emit(SenderEvent::Sent {
                    workspace_id: latest.workspace_id,
                    message_id: *id,
                    next_number,
                });
                self.emit(SenderEvent::Next(next_number));
                match self.wait(Duration::from_millis(u64::from(
                    latest.settings.interval_ms,
                ))) {
                    WaitOutcome::Elapsed => {}
                    WaitOutcome::Stopped => return Ok(FinishReason::Stopped),
                    WaitOutcome::Corner => return Ok(FinishReason::CornerStop),
                }
            }
            self.emit(SenderEvent::RoundCompleted);
            previous_last = last_sent.or(previous_last);
            if !self.input().settings.loop_continuously {
                return Ok(FinishReason::Completed);
            }
            let loop_delay = self.input().settings.loop_delay_ms;
            if loop_delay > 0 {
                match self.wait(Duration::from_millis(u64::from(loop_delay))) {
                    WaitOutcome::Elapsed => {}
                    WaitOutcome::Stopped => return Ok(FinishReason::Stopped),
                    WaitOutcome::Corner => return Ok(FinishReason::CornerStop),
                }
            }
        }
    }

    fn send_one(
        &mut self,
        raw_text: &str,
        cursor: &CursorInput,
        enter_delay_ms: u32,
        typing_interval_ms: u32,
        text_input_mode: TextInputMode,
        random_suffix_enabled: bool,
        random_suffix_count: u32,
    ) -> Result<SendOutcome, String> {
        let text = if random_suffix_enabled && random_suffix_count > 0 {
            self.append_random_suffix(raw_text, random_suffix_count)
        } else {
            raw_text.to_owned()
        };
        if cursor.use_saved_position {
            if let Some(position) = cursor.saved_position {
                self.move_to(position)?;
                self.click()?;
                match self.wait(Duration::from_millis(u64::from(cursor.click_delay_ms))) {
                    WaitOutcome::Elapsed => {}
                    WaitOutcome::Stopped => return Ok(SendOutcome::Stopped),
                    WaitOutcome::Corner => return Ok(SendOutcome::Corner),
                }
            }
        }
        match text_input_mode {
            TextInputMode::Keyboard => {
                if typing_interval_ms == 0 {
                    self.enigo.text(&text).map_err(|error| {
                        tracing::error!(error = %error, "text_input_failed");
                        "键盘输入失败".to_owned()
                    })?;
                } else {
                    let interval = Duration::from_millis(u64::from(typing_interval_ms));
                    for character in text.chars() {
                        if self.stopped() {
                            return Ok(SendOutcome::Stopped);
                        }
                        self.enigo.text(&character.to_string()).map_err(|error| {
                            tracing::error!(error = %error, "text_input_failed");
                            "键盘输入失败".to_owned()
                        })?;
                        match self.wait(interval) {
                            WaitOutcome::Elapsed => {}
                            WaitOutcome::Stopped => return Ok(SendOutcome::Stopped),
                            WaitOutcome::Corner => return Ok(SendOutcome::Corner),
                        }
                    }
                }
            }
            TextInputMode::Clipboard => match self.paste_text(&text)? {
                SendOutcome::Sent => {}
                SendOutcome::Stopped => return Ok(SendOutcome::Stopped),
                SendOutcome::Corner => return Ok(SendOutcome::Corner),
            },
        }
        if cursor.click_before_enter {
            self.click()?;
            match self.wait(Duration::from_millis(u64::from(cursor.click_delay_ms))) {
                WaitOutcome::Elapsed => {}
                WaitOutcome::Stopped => return Ok(SendOutcome::Stopped),
                WaitOutcome::Corner => return Ok(SendOutcome::Corner),
            }
        }
        match self.wait(Duration::from_millis(u64::from(enter_delay_ms))) {
            WaitOutcome::Elapsed => {}
            WaitOutcome::Stopped => return Ok(SendOutcome::Stopped),
            WaitOutcome::Corner => return Ok(SendOutcome::Corner),
        }
        self.enigo
            .key(Key::Return, Direction::Click)
            .map_err(|error| {
                tracing::error!(error = %error, "enter_key_failed");
                "回车输入失败".to_owned()
            })?;
        match cursor.post_enter_click_mode {
            PostEnterClickMode::None => {}
            PostEnterClickMode::CurrentPosition => self.click()?,
            PostEnterClickMode::SavedPosition => {
                if let Some(position) = cursor.saved_position {
                    self.move_to(position)?;
                    self.click()?;
                }
            }
        }
        Ok(SendOutcome::Sent)
    }

    fn append_random_suffix(&mut self, text: &str, count: u32) -> String {
        let count = count.min(32) as usize;
        let mut suffix = String::with_capacity(count);
        for _ in 0..12 {
            suffix.clear();
            let mut pool = RANDOM_SUFFIX_CHARS.to_vec();
            for _ in 0..count {
                if pool.is_empty() {
                    pool.extend_from_slice(&RANDOM_SUFFIX_CHARS);
                }
                let index = self.rng.below(pool.len());
                suffix.push(pool.swap_remove(index));
            }
            if suffix != self.last_suffix {
                break;
            }
        }
        self.last_suffix = suffix.clone();
        tracing::debug!(suffix = %suffix, "random_suffix_appended");
        let mut result = String::with_capacity(text.len() + suffix.len());
        result.push_str(text);
        result.push_str(&suffix);
        result
    }

    fn paste_text(&mut self, text: &str) -> Result<SendOutcome, String> {
        let mut clipboard = Clipboard::new().map_err(|error| {
            tracing::error!(error = %error, "clipboard_init_failed");
            "剪贴板不可用".to_owned()
        })?;
        let previous = clipboard.get_text().ok();
        clipboard.set_text(text).map_err(|error| {
            tracing::error!(error = %error, "clipboard_set_failed");
            "剪贴板写入失败".to_owned()
        })?;
        match self.wait(Duration::from_millis(50)) {
            WaitOutcome::Elapsed => {}
            WaitOutcome::Stopped => {
                restore_clipboard(&mut clipboard, previous);
                return Ok(SendOutcome::Stopped);
            }
            WaitOutcome::Corner => {
                restore_clipboard(&mut clipboard, previous);
                return Ok(SendOutcome::Corner);
            }
        }
        #[cfg(windows)]
        {
            let (title, process_id) = windows_input::foreground_window();
            tracing::debug!(title = %title, process_id, "clipboard_paste_target");
        }
        let paste_result = self.press_ctrl_v();
        let outcome = self.wait(Duration::from_millis(200));
        restore_clipboard(&mut clipboard, previous);
        paste_result?;
        match outcome {
            WaitOutcome::Elapsed => Ok(SendOutcome::Sent),
            WaitOutcome::Stopped => Ok(SendOutcome::Stopped),
            WaitOutcome::Corner => Ok(SendOutcome::Corner),
        }
    }

    fn press_ctrl_v(&mut self) -> Result<(), String> {
        #[cfg(windows)]
        {
            windows_input::ctrl_v();
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Err("剪贴板粘贴仅支持 Windows".to_owned())
        }
    }

    fn move_to(&mut self, target: Position) -> Result<(), String> {
        let (current_x, current_y) = self.enigo.location().map_err(|error| {
            tracing::error!(error = %error, "mouse_location_failed");
            "读取光标位置失败".to_owned()
        })?;
        let delta_x = target.x - current_x;
        let delta_y = target.y - current_y;
        let steps = (delta_x.abs().max(delta_y.abs()) / 40).clamp(1, 16);
        for step in 1..=steps {
            let x = current_x + delta_x * step / steps;
            let y = current_y + delta_y * step / steps;
            if !windows_input::set_cursor_pos(x, y) {
                tracing::error!(x, y, "mouse_move_failed");
                return Err("鼠标移动失败".to_owned());
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        Ok(())
    }

    fn click(&mut self) -> Result<(), String> {
        self.enigo
            .button(Button::Left, Direction::Click)
            .map_err(|error| {
                tracing::error!(error = %error, "mouse_click_failed");
                "鼠标点击失败".to_owned()
            })
    }

    fn shuffle(&mut self, items: &mut [Uuid]) {
        for index in (1..items.len()).rev() {
            let swap_with = self.rng.below(index + 1);
            items.swap(index, swap_with);
        }
    }
}

#[cfg(windows)]
mod windows_input {
    const VK_CONTROL: u8 = 0x11;
    const VK_V: u8 = 0x56;
    const KEYEVENTF_KEYUP: u32 = 0x0002;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra_info: usize);
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn GetForegroundWindow() -> isize;
        fn GetWindowTextW(window: isize, buffer: *mut u16, max_count: i32) -> i32;
        fn GetWindowThreadProcessId(window: isize, process_id: *mut u32) -> u32;
    }

    /// Returns the title and process id of the current foreground window.
    pub fn foreground_window() -> (String, u32) {
        let mut buffer = [0u16; 256];
        let mut process_id = 0u32;
        // SAFETY: The handle comes from the system and the buffers are valid.
        unsafe {
            let window = GetForegroundWindow();
            if window == 0 {
                return (String::new(), 0);
            }
            GetWindowThreadProcessId(window, &mut process_id);
            let length = GetWindowTextW(window, buffer.as_mut_ptr(), buffer.len() as i32);
            (
                String::from_utf16_lossy(&buffer[..length.max(0) as usize]),
                process_id,
            )
        }
    }

    /// Moves the cursor in virtual-screen coordinates, including secondary
    /// monitors. `SendInput` absolute coordinates are limited to the primary
    /// display, so use the dedicated Win32 call instead.
    pub fn set_cursor_pos(x: i32, y: i32) -> bool {
        // SAFETY: `SetCursorPos` has no pointer arguments.
        unsafe { SetCursorPos(x, y) != 0 }
    }

    /// Sends Ctrl+V with the legacy `keybd_event` API, which is more reliable
    /// than `SendInput` for clipboard paste in some foreground applications.
    pub fn ctrl_v() {
        // SAFETY: `keybd_event` has no pointer arguments and only injects the
        // documented virtual-key events.
        unsafe {
            keybd_event(VK_CONTROL, 0, 0, 0);
            std::thread::sleep(std::time::Duration::from_millis(50));
            keybd_event(VK_V, 0, 0, 0);
            std::thread::sleep(std::time::Duration::from_millis(30));
            keybd_event(VK_V, 0, KEYEVENTF_KEYUP, 0);
            std::thread::sleep(std::time::Duration::from_millis(50));
            keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, 0);
        }
    }
}

fn restore_clipboard(clipboard: &mut Clipboard, previous: Option<String>) {
    let result = match previous {
        Some(text) => clipboard.set_text(text),
        None => clipboard.clear(),
    };
    if let Err(error) = result {
        tracing::warn!(error = %error, "clipboard_restore_failed");
    }
}

fn next_number_after(
    input: &SenderInput,
    last_id: Option<Uuid>,
    last_index: usize,
) -> Option<usize> {
    let start = match last_id {
        Some(id) => match input.messages.iter().position(|message| message.id == id) {
            Some(index) => index + 1,
            None => last_index.min(input.messages.len()),
        },
        None => 0,
    };
    if let Some(index) = (start..input.messages.len()).find(|&index| input.messages[index].enabled)
    {
        return Some(index + 1);
    }
    if !input.settings.loop_continuously {
        return None;
    }
    input
        .messages
        .iter()
        .position(|message| message.enabled)
        .map(|index| index + 1)
}

const RANDOM_SUFFIX_CHARS: [char; 14] = [
    '%', '#', '@', '!', '$', '&', '*', '?', '+', '=', '-', '_', '~', '^',
];

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }

    fn below(&mut self, upper: usize) -> usize {
        (self.next_u64() % upper as u64) as usize
    }
}
