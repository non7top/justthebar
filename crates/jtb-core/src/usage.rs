//! The limits of AI coding agents, read from a text file that their status lines write. A line is
//! `tool window used resets written`: the percent of the window's limit used, and when the window
//! resets and the line was written, both in seconds since 1970.
use crate::widget::{Meter, Panel, WidgetState};
use crate::widgeticon::{UsageBar, WidgetIcon};

/// A line older than this is shown faded.
const STALE: u64 = 600;
const HOUR: u64 = 3600;
const WEEK: u64 = 7 * 24 * HOUR;

/// The bars from the top: tool, window, its length and what it is called.
const BARS: [(&str, &str, u64, &str); 4] = [
    ("claude", "5h", 5 * HOUR, "Claude 5h"),
    ("claude", "7d", WEEK, "Claude 7d"),
    ("agy", "5h", 5 * HOUR, "agy 5h"),
    ("agy", "7d", WEEK, "agy 7d"),
];

struct Line {
    used: u8,
    resets: u64,
    written: u64,
}

fn find(text: &str, tool: &str, window: &str) -> Option<Line> {
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next()? != tool || words.next()? != window {
            return None;
        }
        Some(Line {
            used: words.next()?.parse::<u64>().ok()?.min(100) as u8,
            resets: words.next()?.parse().ok()?,
            written: words.next()?.parse().ok()?,
        })
    })
}

/// `1d 4h`, `3h 20m` or `12m`.
fn span(seconds: u64) -> String {
    let minutes = seconds / 60;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes}m"),
        (0, _) => format!("{hours}h {minutes}m"),
        _ => format!("{days}d {hours}h"),
    }
}

/// The bar of one limit and its line of the tooltip.
fn bar(line: &Line, length: u64, name: &str, now: u64) -> (Option<UsageBar>, String) {
    if line.resets <= now {
        return (None, format!("{name}: reset since the last reading"));
    }
    let left = line.resets - now;
    let gone = length.saturating_sub(left);
    let elapsed = (gone * 100 / length) as u8;
    let mut text = format!("{name}: {}% used, resets in {}", line.used, span(left));
    if line.used >= 100 {
        text.push_str(" - used up");
    } else if line.used > elapsed {
        // At the pace so far.
        let out = (gone * u64::from(100 - line.used)) / u64::from(line.used);
        text.push_str(&format!(" - over pace, out in {}", span(out)));
    }
    let age = now.saturating_sub(line.written);
    let stale = age > STALE;
    if stale {
        text.push_str(&format!(" (read {} ago)", span(age)));
    }
    let bar = UsageBar {
        used: line.used,
        elapsed,
        stale,
    };
    (Some(bar), text)
}

/// The panel's row for one limit; no `bar` means its window has reset.
fn meter(line: &Line, bar: Option<UsageBar>, name: &str, now: u64) -> Meter {
    let (value, note) = match bar {
        None => ("reset".to_string(), String::new()),
        Some(bar) if bar.used > bar.elapsed && bar.used < 100 => {
            let length = line.resets - now;
            let gone = match name.ends_with("5h") {
                true => 5 * HOUR,
                false => WEEK,
            }
            .saturating_sub(length);
            let out = gone * u64::from(100 - bar.used) / u64::from(bar.used);
            (format!("{}%", bar.used), format!("out in {}", span(out)))
        }
        Some(bar) => (
            format!("{}%", bar.used),
            format!("resets in {}", span(line.resets - now)),
        ),
    };
    Meter {
        name: name.to_string(),
        value,
        note,
        fill: bar.map_or(0, |bar| bar.used),
        mark: bar.map(|bar| bar.elapsed),
        stale: bar.is_some_and(|bar| bar.stale),
    }
}

/// The widget for the file's `text` at `now`; `problem` says why there is no text.
pub fn usage_state(text: &str, now: u64, problem: Option<&str>) -> WidgetState {
    let mut bars = [None; 4];
    let mut lines = Vec::new();
    let mut meters = Vec::new();
    for (at, (tool, window, length, name)) in BARS.into_iter().enumerate() {
        if let Some(line) = find(text, tool, window) {
            let (shown, told) = bar(&line, length, name, now);
            bars[at] = shown;
            lines.push(told);
            meters.push(meter(&line, shown, name, now));
        }
    }
    let tooltip = match problem {
        Some(problem) => format!("AI usage: {problem}"),
        None if lines.is_empty() => "AI usage: no readings in the file".to_string(),
        None => lines.join("\n"),
    };
    WidgetState {
        icon: Some(WidgetIcon::Usage { bars }),
        symbol: String::new(),
        label: String::new(),
        detail: String::new(),
        tooltip,
        tint: None,
        clock: None,
        panel: (!meters.is_empty()).then_some(Panel::Meters(meters)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(state: &WidgetState) -> [Option<UsageBar>; 4] {
        match state.icon {
            Some(WidgetIcon::Usage { bars }) => bars,
            _ => panic!("not the usage icon"),
        }
    }

    #[test]
    fn a_limit_used_faster_than_its_window_passes_is_over_pace() {
        // Half of the five hours are left and 80% of the limit is used.
        let text = "claude 5h 80 19000 9990\nagy 7d 10 999999 10\njunk\n";
        let state = usage_state(text, 10000, None);
        let bars = bars(&state);
        assert_eq!(
            bars[0],
            Some(UsageBar {
                used: 80,
                elapsed: 50,
                stale: false
            })
        );
        assert_eq!(bars[1], None);
        assert!(bars[3].is_some_and(|b| b.stale));
        assert!(state
            .tooltip
            .starts_with("Claude 5h: 80% used, resets in 2h 30m - over pace, out in 37m\n"));
    }

    #[test]
    fn a_window_that_has_reset_shows_nothing_used() {
        let state = usage_state("claude 5h 80 500 400", 1000, None);
        assert_eq!(bars(&state), [None; 4]);
        assert_eq!(state.tooltip, "Claude 5h: reset since the last reading");
        let missing = usage_state("", 1000, Some("no file chosen"));
        assert_eq!(missing.tooltip, "AI usage: no file chosen");
    }
}
