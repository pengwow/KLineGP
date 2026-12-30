use std::io::{IsTerminal, stdin, stdout};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use klinegp_cli::Input;
use klinegp_cli::app::TuiApp;
use klinegp_cli::data::{SYMBOLS, load_csv, period_label};
use klinegp_core::Period;
use klinegp_tui::{ColorMode, PlaybackSpeed, PointerInput, ThemeMode, to_ansi, to_plain_text};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    self, DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture, Event,
    KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::Rect;

#[derive(Debug)]
struct Cli {
    symbol: usize,
    period: Period,
    period_explicit: bool,
    csv: Option<PathBuf>,
    title: Option<String>,
    color: ColorMode,
    theme: ThemeMode,
    play: bool,
    speed: PlaybackSpeed,
    speed_explicit: bool,
    cols: u16,
    rows: u16,
    once: bool,
    ansi: bool,
    stats: bool,
    help: bool,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = parse_args(std::env::args().skip(1))?;
    if cli.help {
        print_help();
        return Ok(());
    }
    let mut app = build_app(&cli)?;
    let interactive = !cli.once && !cli.ansi && stdout().is_terminal() && stdin().is_terminal();
    if interactive {
        let mut terminal = ratatui::try_init()?;
        let result = run_loop(&mut terminal, &mut app);
        ratatui::restore();
        result?;
    } else {
        render_once(&mut app, &cli)?;
    }
    Ok(())
}

fn build_app(cli: &Cli) -> Result<TuiApp, Box<dyn std::error::Error>> {
    let mut app = if let Some(path) = &cli.csv {
        let period = if cli.period_explicit {
            cli.period
        } else {
            Period::Day1
        };
        let series = load_csv(path, period)?;
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("csv");
        let title = cli
            .title
            .clone()
            .unwrap_or_else(|| format!("KLineGP | CSV {file_name} | {}", period_label(period)));
        TuiApp::new(series, title, cli.color)
    } else {
        let mut app = TuiApp::synthetic(cli.symbol, cli.period, cli.color)?;
        if let Some(title) = &cli.title {
            app = app.with_title(title.clone());
        }
        app
    };
    let _ = app.set_theme_mode(cli.theme);
    let _ = app.set_speed(cli.speed);
    if cli.play {
        let _ = app.set_playing(true);
    }
    // Keep parsing results visible in --stats mode for quick manual inspection.
    if cli.stats {
        eprintln!(
            "title={:?} symbol={} period={:?} color={} theme={} speed={} playing={}",
            app.title(),
            cli.symbol,
            cli.period,
            app.color_mode().label(),
            app.theme_mode().id(),
            app.speed().id(),
            app.is_playing()
        );
    }
    Ok(app)
}

fn render_once(app: &mut TuiApp, cli: &Cli) -> Result<(), Box<dyn std::error::Error>> {
    let area = Rect::new(0, 0, cli.cols, cli.rows);
    let mut buffer = Buffer::empty(area);
    let stats = app.render(area, &mut buffer);
    if cli.ansi {
        print!("{}", to_ansi(&buffer, area));
    } else {
        print!("{}", to_plain_text(&buffer, area));
    }
    if cli.stats {
        eprintln!(
            "once cols={} rows={} prims={} scene_build_us={:.1} render_us={:.1} stats={:?} theme={} speed={} playing={}",
            cli.cols,
            cli.rows,
            app.last_scene_prims(),
            app.last_scene_build_us(),
            app.last_render_us(),
            stats,
            app.theme_mode().id(),
            app.speed().id(),
            app.is_playing()
        );
    }
    Ok(())
}

struct PlaybackClock {
    deadline: Option<Instant>,
    last_speed: PlaybackSpeed,
}

impl PlaybackClock {
    fn new(speed: PlaybackSpeed) -> Self {
        Self {
            deadline: None,
            last_speed: speed,
        }
    }

    fn sync(&mut self, playing: bool, speed: PlaybackSpeed, now: Instant) {
        if !playing {
            self.deadline = None;
            self.last_speed = speed;
            return;
        }
        if self.deadline.is_none() || self.last_speed != speed {
            self.deadline = Some(now + Duration::from_millis(u64::from(speed.interval_ms())));
        }
        self.last_speed = speed;
    }

    fn poll_timeout(&self, now: Instant) -> Duration {
        let cap = Duration::from_millis(250);
        match self.deadline {
            Some(deadline) => deadline.saturating_duration_since(now).min(cap),
            None => cap,
        }
    }

    fn take_due(&mut self, now: Instant) -> bool {
        match self.deadline {
            Some(deadline) if now >= deadline => {
                self.deadline =
                    Some(now + Duration::from_millis(u64::from(self.last_speed.interval_ms())));
                true
            }
            _ => false,
        }
    }
}

struct MouseCaptureGuard;

impl MouseCaptureGuard {
    fn enable() -> std::io::Result<Self> {
        execute!(stdout(), EnableMouseCapture, EnableFocusChange)?;
        Ok(Self)
    }
}

impl Drop for MouseCaptureGuard {
    fn drop(&mut self) {
        let _ = execute!(stdout(), DisableFocusChange, DisableMouseCapture);
    }
}

fn run_loop(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut TuiApp,
) -> Result<(), Box<dyn std::error::Error>> {
    let mouse_capture = MouseCaptureGuard::enable()?;
    let result = run_event_loop(terminal, app);
    drop(mouse_capture);
    result
}

fn run_event_loop(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut TuiApp,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut clock = PlaybackClock::new(app.speed());
    loop {
        terminal.draw(|frame| {
            let area = frame.area();
            app.render(area, frame.buffer_mut());
        })?;
        let now = Instant::now();
        clock.sync(app.is_playing(), app.speed(), now);
        if clock.take_due(now) && app.advance_tick() {
            continue;
        }
        if event::poll(clock.poll_timeout(now))? {
            let event = event::read()?;
            match event {
                Event::Key(key)
                    if key.kind == KeyEventKind::Press
                        && let Some(input) = map_key(key.code, key.modifiers) =>
                {
                    if app.handle_input(input) {
                        break;
                    }
                }
                other => {
                    if let Some(pointer) = map_mouse_event(other) {
                        app.handle_pointer(pointer);
                    }
                }
            }
        }
    }
    Ok(())
}

fn map_mouse_event(event: Event) -> Option<PointerInput> {
    match event {
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column,
            row,
            ..
        }) => Some(PointerInput::Move { column, row }),
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            ..
        }) => Some(PointerInput::Click { column, row }),
        Event::FocusLost => Some(PointerInput::Leave),
        _ => None,
    }
}

fn map_key(code: KeyCode, modifiers: KeyModifiers) -> Option<Input> {
    if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
        return Some(Input::Quit);
    }
    match code {
        KeyCode::Char('q') | KeyCode::Esc => Some(Input::Quit),
        KeyCode::Char('h') | KeyCode::Char('a') | KeyCode::Left => Some(Input::PanLeft),
        KeyCode::Char('l') | KeyCode::Char('d') | KeyCode::Right => Some(Input::PanRight),
        KeyCode::Char('+') | KeyCode::Char('=') => Some(Input::ZoomIn),
        KeyCode::Char('-') | KeyCode::Char('_') => Some(Input::ZoomOut),
        KeyCode::Char('f') => Some(Input::Follow),
        KeyCode::Char('r') => Some(Input::Reset),
        KeyCode::Char('H') => Some(Input::CursorLeft),
        KeyCode::Char('L') => Some(Input::CursorRight),
        KeyCode::Char('K') => Some(Input::CursorUp),
        KeyCode::Char('J') => Some(Input::CursorDown),
        KeyCode::Char('c') => Some(Input::ClearCursor),
        KeyCode::Char(' ') => Some(Input::TogglePlayback),
        KeyCode::Char('s') => Some(Input::CycleSpeed),
        KeyCode::Char('t') => Some(Input::ToggleTheme),
        KeyCode::Char('p') => Some(Input::CyclePeriod),
        _ => None,
    }
}

fn parse_args<I>(args: I) -> Result<Cli, String>
where
    I: IntoIterator<Item = String>,
{
    let mut cli = Cli {
        symbol: 0,
        period: Period::Hour1,
        period_explicit: false,
        csv: None,
        title: None,
        color: ColorMode::TrueColor,
        theme: ThemeMode::Dark,
        play: false,
        speed: PlaybackSpeed::One,
        speed_explicit: false,
        cols: 100,
        rows: 32,
        once: false,
        ansi: false,
        stats: false,
        help: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => cli.help = true,
            "--once" | "--plain" => cli.once = true,
            "--ansi" => cli.ansi = true,
            "--stats" => cli.stats = true,
            "--symbol" => {
                let value = next_value(&mut args, "--symbol")?;
                cli.symbol = parse_symbol(&value)?;
            }
            "--period" => {
                let value = next_value(&mut args, "--period")?;
                cli.period = parse_period(&value)?;
                cli.period_explicit = true;
            }
            "--csv" => {
                cli.csv = Some(PathBuf::from(next_value(&mut args, "--csv")?));
            }
            "--title" => {
                cli.title = Some(next_value(&mut args, "--title")?);
            }
            "--color" => {
                let value = next_value(&mut args, "--color")?;
                cli.color = ColorMode::parse(&value)
                    .ok_or_else(|| format!("invalid --color value: {value}"))?;
            }
            "--theme" => {
                let value = next_value(&mut args, "--theme")?;
                cli.theme = ThemeMode::parse(&value)
                    .ok_or_else(|| format!("invalid --theme value: {value}"))?;
            }
            "--play" => {
                cli.play = true;
            }
            "--speed" => {
                let value = next_value(&mut args, "--speed")?;
                cli.speed = PlaybackSpeed::parse(&value)
                    .ok_or_else(|| format!("invalid --speed value: {value}"))?;
                cli.speed_explicit = true;
            }
            "--cols" => {
                let value = next_value(&mut args, "--cols")?;
                cli.cols = value
                    .parse::<u16>()
                    .map_err(|_| format!("invalid --cols value: {value}"))?
                    .max(1);
            }
            "--rows" => {
                let value = next_value(&mut args, "--rows")?;
                cli.rows = value
                    .parse::<u16>()
                    .map_err(|_| format!("invalid --rows value: {value}"))?
                    .max(1);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if cli.csv.is_some() && (cli.play || cli.speed_explicit) {
        return Err("--play and --speed apply only to synthetic data, not --csv".to_string());
    }
    Ok(cli)
}

fn next_value<I>(args: &mut I, flag: &str) -> Result<String, String>
where
    I: Iterator<Item = String>,
{
    args.next()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn parse_symbol(value: &str) -> Result<usize, String> {
    if let Ok(index) = value.parse::<usize>() {
        if index < SYMBOLS.len() {
            return Ok(index);
        }
        return Err(format!("symbol index out of range: {index}"));
    }
    SYMBOLS
        .iter()
        .position(|symbol| symbol.code.eq_ignore_ascii_case(value))
        .ok_or_else(|| format!("unknown symbol: {value}"))
}

fn parse_period(value: &str) -> Result<Period, String> {
    match value {
        "1m" => Ok(Period::Min1),
        "5m" => Ok(Period::Min5),
        "15m" => Ok(Period::Min15),
        "30m" => Ok(Period::Min30),
        "1h" | "1H" => Ok(Period::Hour1),
        "4h" | "4H" => Ok(Period::Hour4),
        "d" | "D" | "1d" => Ok(Period::Day1),
        "w" | "W" | "1w" => Ok(Period::Week1),
        "M" | "1M" => Ok(Period::Month1),
        _ => Err(format!("unknown period: {value}")),
    }
}

fn print_help() {
    println!(
        r#"KLineGP terminal chart (klinegp)

USAGE:
  klinegp [OPTIONS]

OPTIONS:
  --symbol <INDEX|CODE>   Synthetic symbol: 0 KLINE-DEMO, 1 ALPHA, 2 BETA [default: 0]
  --period <1m|5m|15m|30m|1h|4h|d|w|M>  Period for synthetic data or CSV ingest [default: 1h]
  --csv <PATH>            Read ts,open,high,low,close[,volume] rows instead of synthetic data
  --title <TEXT>          Override the header title
  --color <truecolor|256|16|mono>  Terminal palette [default: truecolor]
  --theme <dark|light>    Chart theme, independent of --color [default: dark]
  --play                  Start synthetic playback in interactive mode; --once/--ansi still print only the initial frame
  --speed <1x|4x|16x>     Synthetic playback speed [default: 1x]
  --once                  Render one plain-text frame and exit (also used when stdout or stdin is not a TTY)
  --ansi                  Render one ANSI frame and exit
  --cols <N> --rows <N>   Snapshot size [default: 100x32]
  --stats                 Print scene/render timings and rasterizer stats to stderr
  -h, --help              Show this help

  --play/--speed apply only to synthetic data and are rejected with --csv.

INTERACTIVE KEYS:
  Space: play/pause   s: speed 1x/4x/16x   t: theme   p: period
  H/L/K/J: move crosshair   c: clear crosshair
  h/l or arrows: pan   a/d: pan   +/-: zoom   f: follow latest   r: reset   q/Esc/Ctrl-C: quit

MOUSE (read-only):
  move: crosshair or hovered marker preview   click: select overlay
  No editing, dragging, fixed marker card or built-in market data feed.
"#
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEvent;

    #[test]
    fn parses_defaults_and_flags() {
        let cli = parse_args(
            [
                "--symbol", "ALPHA", "--period", "4H", "--color", "256", "--cols", "120",
                "--stats", "--once",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        assert_eq!(cli.symbol, 1);
        assert_eq!(cli.period, Period::Hour4);
        assert_eq!(cli.color, ColorMode::Ansi256);
        assert_eq!(cli.cols, 120);
        assert_eq!(cli.rows, 32);
        assert!(cli.stats && cli.once);
        assert!(!cli.ansi);
    }

    #[test]
    fn maps_keys_to_semantic_inputs() {
        assert_eq!(
            map_key(KeyCode::Char('h'), KeyModifiers::NONE),
            Some(Input::PanLeft)
        );
        assert_eq!(
            map_key(KeyCode::Right, KeyModifiers::NONE),
            Some(Input::PanRight)
        );
        assert_eq!(
            map_key(KeyCode::Char('+'), KeyModifiers::NONE),
            Some(Input::ZoomIn)
        );
        assert_eq!(
            map_key(KeyCode::Char('-'), KeyModifiers::NONE),
            Some(Input::ZoomOut)
        );
        assert_eq!(
            map_key(KeyCode::Char('q'), KeyModifiers::NONE),
            Some(Input::Quit)
        );
        assert_eq!(
            map_key(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Some(Input::Quit)
        );
        assert_eq!(map_key(KeyCode::Char('x'), KeyModifiers::NONE), None);
    }

    #[test]
    fn cursor_keys_map_to_crosshair_inputs() {
        assert_eq!(
            map_key(KeyCode::Char('H'), KeyModifiers::SHIFT),
            Some(Input::CursorLeft)
        );
        assert_eq!(
            map_key(KeyCode::Char('L'), KeyModifiers::SHIFT),
            Some(Input::CursorRight)
        );
        assert_eq!(
            map_key(KeyCode::Char('K'), KeyModifiers::SHIFT),
            Some(Input::CursorUp)
        );
        assert_eq!(
            map_key(KeyCode::Char('J'), KeyModifiers::SHIFT),
            Some(Input::CursorDown)
        );
        assert_eq!(
            map_key(KeyCode::Char('c'), KeyModifiers::NONE),
            Some(Input::ClearCursor)
        );
    }

    #[test]
    fn parse_playback_and_theme_flags() {
        let cli = parse_args(
            ["--theme", "light", "--speed", "4x", "--play"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        assert_eq!(cli.theme, ThemeMode::Light);
        assert_eq!(cli.speed, PlaybackSpeed::Four);
        assert!(cli.play);
        assert!(parse_args(["--speed", "2x"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--theme", "neon"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--theme"].into_iter().map(String::from)).is_err());
        assert!(
            parse_args(
                ["--csv", "data.csv", "--play"]
                    .into_iter()
                    .map(String::from)
            )
            .is_err()
        );
        assert!(
            parse_args(
                ["--csv", "data.csv", "--speed", "4x"]
                    .into_iter()
                    .map(String::from)
            )
            .is_err()
        );
        assert!(
            parse_args(["--csv", "data.csv"].into_iter().map(String::from))
                .unwrap()
                .csv
                .is_some()
        );
        let cli = parse_args(["--period", "5m"].into_iter().map(String::from)).unwrap();
        assert_eq!(cli.period, Period::Min5);
    }

    #[test]
    fn playback_keys_cover_controls() {
        assert_eq!(
            map_key(KeyCode::Char(' '), KeyModifiers::NONE),
            Some(Input::TogglePlayback)
        );
        assert_eq!(
            map_key(KeyCode::Char('s'), KeyModifiers::NONE),
            Some(Input::CycleSpeed)
        );
        assert_eq!(
            map_key(KeyCode::Char('t'), KeyModifiers::NONE),
            Some(Input::ToggleTheme)
        );
        assert_eq!(
            map_key(KeyCode::Char('p'), KeyModifiers::NONE),
            Some(Input::CyclePeriod)
        );
        assert_eq!(
            map_key(KeyCode::Char('H'), KeyModifiers::SHIFT),
            Some(Input::CursorLeft)
        );
        assert_eq!(
            map_key(KeyCode::Char('L'), KeyModifiers::SHIFT),
            Some(Input::CursorRight)
        );
        assert_eq!(
            map_key(KeyCode::Char('K'), KeyModifiers::SHIFT),
            Some(Input::CursorUp)
        );
        assert_eq!(
            map_key(KeyCode::Char('J'), KeyModifiers::SHIFT),
            Some(Input::CursorDown)
        );
        assert_eq!(
            map_key(KeyCode::Char('c'), KeyModifiers::NONE),
            Some(Input::ClearCursor)
        );
        assert_eq!(
            map_key(KeyCode::Char('h'), KeyModifiers::NONE),
            Some(Input::PanLeft)
        );
        assert_eq!(map_key(KeyCode::Char('x'), KeyModifiers::NONE), None);
        assert_eq!(map_key(KeyCode::F(5), KeyModifiers::NONE), None);
    }

    #[test]
    fn playback_clock_is_idle_when_paused_and_ticks_at_speed() {
        let base = Instant::now();
        let mut clock = PlaybackClock::new(PlaybackSpeed::One);
        clock.sync(false, PlaybackSpeed::One, base);
        assert!(!clock.take_due(base + Duration::from_secs(1)));
        assert_eq!(
            clock.poll_timeout(base + Duration::from_secs(1)),
            Duration::from_millis(250)
        );

        for (speed, interval) in [
            (PlaybackSpeed::One, 500u64),
            (PlaybackSpeed::Four, 125),
            (PlaybackSpeed::Sixteen, 31),
        ] {
            let mut clock = PlaybackClock::new(speed);
            clock.sync(true, speed, base);
            assert!(!clock.take_due(base + Duration::from_millis(interval - 1)));
            assert!(clock.take_due(base + Duration::from_millis(interval)));
            assert!(!clock.take_due(base + Duration::from_millis(interval)));
            assert!(clock.take_due(base + Duration::from_millis(interval * 2)));
            assert!(clock.poll_timeout(base) <= Duration::from_millis(250));
        }

        let mut clock = PlaybackClock::new(PlaybackSpeed::One);
        clock.sync(true, PlaybackSpeed::One, base);
        clock.sync(true, PlaybackSpeed::Four, base + Duration::from_millis(300));
        assert!(!clock.take_due(base + Duration::from_millis(424)));
        assert!(clock.take_due(base + Duration::from_millis(425)));
    }

    #[test]
    fn early_pointer_event_does_not_postpone_due_tick() {
        let base = Instant::now();
        let mut clock = PlaybackClock::new(PlaybackSpeed::One);
        clock.sync(true, PlaybackSpeed::One, base);
        let before_tick = base + Duration::from_millis(100);
        clock.sync(true, PlaybackSpeed::One, before_tick);
        assert_eq!(clock.poll_timeout(before_tick), Duration::from_millis(250));
        assert!(!clock.take_due(before_tick));
        assert!(!clock.take_due(base + Duration::from_millis(499)));
        assert!(clock.take_due(base + Duration::from_millis(500)));
    }

    #[test]
    fn build_app_applies_playback_and_theme() {
        let cli = parse_args(
            ["--theme", "light", "--speed", "4x", "--play"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        let app = build_app(&cli).unwrap();
        assert!(app.is_playing());
        assert_eq!(app.speed(), PlaybackSpeed::Four);
        assert_eq!(app.theme_mode(), ThemeMode::Light);

        let cli = parse_args(
            ["--once", "--play", "--speed", "16x"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        let app = build_app(&cli).unwrap();
        assert_eq!(app.ticks(), 0, "--once must not advance playback");
        assert!(app.is_playing());
        assert_eq!(app.speed(), PlaybackSpeed::Sixteen);
    }

    #[test]
    fn map_mouse_event_readonly() {
        let moved = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: 7,
            row: 3,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(
            map_mouse_event(moved),
            Some(PointerInput::Move { column: 7, row: 3 })
        );
        let down = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 9,
            row: 4,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(
            map_mouse_event(down),
            Some(PointerInput::Click { column: 9, row: 4 })
        );
        assert_eq!(map_mouse_event(Event::FocusLost), Some(PointerInput::Leave));
        let right = Event::Mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Right),
            column: 1,
            row: 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(map_mouse_event(right), None);
        let scroll = Event::Mouse(MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: 1,
            row: 1,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(map_mouse_event(scroll), None);
        assert_eq!(map_mouse_event(Event::Resize(100, 40)), None);
        assert_eq!(
            map_mouse_event(Event::Key(KeyEvent::new(
                KeyCode::Char('q'),
                KeyModifiers::NONE
            ))),
            None
        );
    }

    fn fnv1a64(bytes: &[u8]) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }

    fn snapshot_for(args: &[&str]) -> String {
        let cli = parse_args(args.iter().map(|value| String::from(*value))).unwrap();
        let mut app = build_app(&cli).unwrap();
        let area = Rect::new(0, 0, cli.cols, cli.rows);
        let mut buffer = Buffer::empty(area);
        let _ = app.render(area, &mut buffer);
        if cli.ansi {
            to_ansi(&buffer, area)
        } else {
            to_plain_text(&buffer, area)
        }
    }

    #[test]
    fn default_once_and_ansi_output_match_pre_change_baseline() {
        let once = snapshot_for(&[
            "--symbol", "0", "--period", "1h", "--cols", "80", "--rows", "24", "--once",
        ]);
        assert_eq!(
            once.len(),
            2968,
            "default --once output length drifted from the 0.5.0 baseline"
        );
        assert_eq!(
            fnv1a64(once.as_bytes()),
            0xa802_777a_bcdd_2d72_u64,
            "default --once output bytes drifted from the 0.5.0 baseline"
        );
        let ansi = snapshot_for(&[
            "--symbol", "0", "--period", "1h", "--cols", "80", "--rows", "24", "--ansi", "--color",
            "mono",
        ]);
        assert_eq!(
            ansi.len(),
            3812,
            "default --ansi --color mono output length drifted from the 0.5.0 baseline"
        );
        assert_eq!(
            fnv1a64(ansi.as_bytes()),
            0xbd03_0d95_cd88_fdf4_u64,
            "default --ansi --color mono output bytes drifted from the 0.5.0 baseline"
        );
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse_args(["--nope"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--symbol", "99"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--period", "2h"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--color", "x"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--cols"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--cols", "0x"].into_iter().map(String::from)).is_err());
    }
}
