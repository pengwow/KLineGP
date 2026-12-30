use std::io::{IsTerminal, stdin, stdout};
use std::path::PathBuf;
use std::time::Duration;

use klinegp_cli::Input;
use klinegp_cli::app::TuiApp;
use klinegp_cli::data::{SYMBOLS, load_csv, period_label};
use klinegp_core::Period;
use klinegp_tui::{ColorMode, to_ansi, to_plain_text};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;

#[derive(Debug)]
struct Cli {
    symbol: usize,
    period: Period,
    period_explicit: bool,
    csv: Option<PathBuf>,
    title: Option<String>,
    color: ColorMode,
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
    let app = if let Some(path) = &cli.csv {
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
    // Keep parsing results visible in --stats mode for quick manual inspection.
    if cli.stats {
        eprintln!(
            "title={:?} symbol={} period={:?} color={}",
            app.title(),
            cli.symbol,
            cli.period,
            app.color_mode().label()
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
            "once cols={} rows={} prims={} scene_build_us={:.1} render_us={:.1} stats={:?}",
            cli.cols,
            cli.rows,
            app.last_scene_prims(),
            app.last_scene_build_us(),
            app.last_render_us(),
            stats
        );
    }
    Ok(())
}

fn run_loop(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut TuiApp,
) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        terminal.draw(|frame| {
            let area = frame.area();
            app.render(area, frame.buffer_mut());
        })?;
        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && let Some(input) = map_key(key.code, key.modifiers)
            && app.handle_input(input)
        {
            break;
        }
    }
    Ok(())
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
        "KLineGP terminal chart (klinegp)\n\
\n\
USAGE:\n  klinegp [OPTIONS]\n\
\n\
OPTIONS:\n  --symbol <INDEX|CODE>   Synthetic symbol: 0 KLINE-DEMO, 1 ALPHA, 2 BETA [default: 0]\n  --period <1m|5m|15m|30m|1h|4h|d|w|M>  Synthetic period [default: 1h]\n  --csv <PATH>            Read ts,open,high,low,close[,volume] rows instead of synthetic data\n  --title <TEXT>          Override the header title\n  --color <truecolor|256|16|mono>  Output palette [default: truecolor]\n  --once                  Render one plain-text frame and exit (also used when stdout or stdin is not a TTY)\n  --ansi                  Render one ANSI frame and exit\n  --cols <N> --rows <N>   Snapshot size [default: 100x32]\n  --stats                 Print scene/render timings and rasterizer stats to stderr\n  -h, --help              Show this help\n\
\n\
INTERACTIVE KEYS:\n  h/l or arrows: pan   +/-: zoom   f: follow latest   r: reset   q/Esc/Ctrl-C: quit\n"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn rejects_bad_arguments() {
        assert!(parse_args(["--nope"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--symbol", "99"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--period", "2h"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--color", "x"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--cols"].into_iter().map(String::from)).is_err());
        assert!(parse_args(["--cols", "0x"].into_iter().map(String::from)).is_err());
    }
}
