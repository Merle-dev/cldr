use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use anyhow::Result;
use chrono::{Datelike, NaiveDate, Utc};
use chrono_tz::Europe;
use clap::Parser;
use directories::UserDirs;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event;
use ratatui::layout::{Constraint, Layout, Spacing};
use ratatui::style::{Style, Stylize};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets::{Block, List, ListItem, Paragraph, Widget};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    date: Option<String>,
}

type CalendarMap = HashMap<(i32, u32, u32), Vec<String>>;
static DAY_DATA: LazyLock<Mutex<CalendarMap>> =
    LazyLock::new(|| Mutex::new(load_calendar().expect("Could not load calendar")));

static FILE_LOCATION: LazyLock<PathBuf> = LazyLock::new(|| {
    UserDirs::new()
        .map(|dirs| dirs.home_dir().join("calendar.json"))
        .expect("Could not find home directory")
});

const DAY_NAMES: [&'static str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

const MONTH_NAMES: [&'static str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

fn save(date: (i32, u32, u32), content: Vec<String>) {
    if let Some(data) = DAY_DATA.lock().unwrap().get_mut(&date) {
        *data = content.clone();
    } else {
        DAY_DATA.lock().unwrap().insert(date, content);
    }
}

fn save_calendar() -> std::io::Result<()> {
    let file = File::create(&*FILE_LOCATION)?;
    let writer = BufWriter::new(file);

    let data = to_savable(&DAY_DATA.lock().unwrap().clone());
    serde_json::to_writer(writer, &data)?;
    Ok(())
}

fn load_calendar() -> std::io::Result<CalendarMap> {
    let file = File::open(&*FILE_LOCATION)?;
    let reader = BufReader::new(file);

    // Deserialize the JSON back into a HashMap
    let data = serde_json::from_reader(reader)?;
    Ok(from_loaded(data))
}

fn to_savable(map: &CalendarMap) -> HashMap<String, Vec<String>> {
    map.iter()
        .map(|((y, m, d), tasks)| (format!("{}-{}-{}", y, m, d), tasks.clone()))
        .collect()
}

fn from_loaded(map: HashMap<String, Vec<String>>) -> CalendarMap {
    map.into_iter()
        .filter_map(|(k, v)| {
            let parts: Vec<&str> = k.split('-').collect();
            if parts.len() == 3 {
                let y = parts[0].parse().ok()?;
                let m = parts[1].parse().ok()?;
                let d = parts[2].parse().ok()?;
                Some(((y, m, d), v))
            } else {
                None
            }
        })
        .filter(|(_, v)| !(v.len() == 1 && v[0].is_empty()))
        .collect()
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let terminal = ratatui::init();
    let result = run(terminal, cli);
    ratatui::restore();
    save_calendar()?;
    result
}

fn run(mut terminal: DefaultTerminal, cli: Cli) -> Result<()> {
    let mut date: NaiveDate = cli
        .date
        .map(|str| {
            str.split('.')
                .map(|s| s.parse::<i32>())
                .flatten()
                .collect::<Vec<i32>>()
        })
        .filter(|parts| parts.len() == 3 || parts.len() == 2)
        .and_then(|part| {
            NaiveDate::from_ymd_opt(
                part.get(2).cloned().unwrap_or(Utc::now().year()),
                part[1] as u32,
                part[0] as u32,
            )
        })
        .unwrap_or_else(|| {
            let utc = Utc::now().with_timezone(&Europe::Amsterdam);
            NaiveDate::from_ymd_opt(utc.year(), utc.month(), utc.day()).unwrap()
        });

    let mut month = get_chrono_data(date);
    month.days.reverse();
    loop {
        terminal.draw(|frame| frame.render_widget(month.clone(), frame.area()))?;
        if let Some(key) = event::read()?.as_key_press_event() {
            match key.code {
                event::KeyCode::Esc => return Ok(()),
                event::KeyCode::Left => month.selected = month.selected.saturating_sub(1),
                event::KeyCode::Up => month.selected = month.selected.saturating_sub(7),
                event::KeyCode::Down => month.selected = (month.selected + 7).min(month.days.len()),
                event::KeyCode::Right => {
                    month.selected = (month.selected + 1).min(month.days.len())
                }
                event::KeyCode::BackTab => {
                    new_month(month.clone(), date, false).map(|new_time| (date, month) = new_time);
                }
                event::KeyCode::Tab => {
                    new_month(month.clone(), date, true).map(|new_time| (date, month) = new_time);
                }
                event::KeyCode::Char(ch) => {
                    let selected = month.days.len().saturating_sub(1) - month.selected;
                    let _ = month.days.get_mut(selected).map(|day| {
                        day.content
                            .last_mut()
                            .map(|line| line.push(ch))
                            .unwrap_or_else(|| {
                                day.content.push(ch.to_string());
                            })
                    });
                    save(
                        (month.index.0, month.index.1, month.selected as u32 + 1),
                        month
                            .days
                            .get(selected)
                            .map(|d| d.content.clone())
                            .unwrap_or(vec![]),
                    );
                }
                event::KeyCode::Backspace => {
                    let selected = month.days.len().saturating_sub(1) - month.selected;
                    let _ = month.days.get_mut(selected).and_then(|day| {
                        day.content
                            .last_mut()
                            .and_then(|line| line.pop().map(|c| c.to_string()))
                            .or_else(|| day.content.pop())
                    });
                    save(
                        (month.index.0, month.index.1, month.selected as u32 + 1),
                        month
                            .days
                            .get(selected)
                            .map(|d| d.content.clone())
                            .unwrap_or(vec![]),
                    );
                }
                event::KeyCode::Enter => {
                    let selected = month.days.len().saturating_sub(1) - month.selected;
                    month
                        .days
                        .get_mut(selected)
                        .map(|day| day.content.push(String::new()));
                    save(
                        (month.index.0, month.index.1, month.selected as u32 + 1),
                        month
                            .days
                            .get(selected)
                            .map(|d| d.content.clone())
                            .unwrap_or(vec![]),
                    );
                }
                _ => (),
            }
        }
    }
}

fn new_month(
    old_month: Month,
    old_date: NaiveDate,
    next_month: bool,
) -> Option<(NaiveDate, Month)> {
    let (year, month) = if next_month {
        if old_date.month() == 12 {
            (old_date.year() + 1, 1)
        } else {
            (old_date.year(), old_date.month() + 1)
        }
    } else {
        if old_date.month() == 1 {
            (old_date.year() - 1, 12)
        } else {
            (old_date.year(), old_date.month() - 1)
        }
    };

    let days_in_month = {
        let (next_year, next_month) = if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        };
        NaiveDate::from_ymd_opt(year, month, 1)
            .unwrap()
            .signed_duration_since(NaiveDate::from_ymd_opt(next_year, next_month, 1).unwrap())
            .num_days() as u32
    };

    let new_date = NaiveDate::from_ymd_opt(year, month, old_date.day().min(days_in_month)).unwrap();
    let new_month = get_chrono_data(new_date);
    Some(new_date).zip(Some(Month {
        selected: old_month.selected,
        days: new_month.days.into_iter().rev().collect(),
        current_day: {
            let utc = Utc::now().with_timezone(&Europe::Amsterdam);
            utc.year() == new_date.year() && utc.month() == new_date.month()
        }
        .then(|| new_date.day() as usize),
        index: (year, month),
        ..new_month
    }))
}

#[derive(Clone, Debug)]
struct Day {
    name_index: usize,
    flags: HashSet<char>,
    content: Vec<String>,
}

impl Day {
    fn new(date: (i32, u32, u32), name_index: usize, flags: Vec<char>) -> Self {
        Self {
            name_index,
            flags: HashSet::from_iter(flags.iter().cloned()),
            content: DAY_DATA
                .lock()
                .unwrap()
                .get(&date)
                .cloned()
                .unwrap_or(vec![]),
        }
    }
}

#[derive(Clone, Debug)]
struct Month {
    index: (i32, u32),
    days: Vec<Day>,
    name: String,
    current_day: Option<usize>,
    selected: usize,
    first_week: usize,
}

impl Widget for Month {
    fn render(self, area: ratatui::prelude::Rect, buf: &mut ratatui::prelude::Buffer) {
        let [name, rest_area] =
            Layout::vertical([Constraint::Length(2), Constraint::Fill(1)]).areas(area);

        let constraints_horizontal = (0..7).map(|_| Constraint::Max(20));
        let constraints_vertical = (0..6).map(|_| Constraint::Length(5));
        let constraint_front = [Constraint::Length(5), Constraint::Fill(1)];
        let day_parts = Layout::horizontal(constraint_front);
        let days = Layout::horizontal(constraints_horizontal).spacing(Spacing::Overlap(1));
        let weeks = Layout::vertical(constraints_vertical).spacing(Spacing::Space(1));
        let wcells = weeks.split(rest_area);

        let mut days_clone = self.days.clone();

        Paragraph::new(self.name).bold().yellow().render(name, buf);

        wcells.iter().enumerate().for_each(|(week_index, col)| {
            let [week_num, week_display] = day_parts.areas(*col);
            let day_cells = days.split(week_display);
            Paragraph::new(format!("\n\n {}", self.first_week + week_index))
                // .block(Block::bordered())
                .bold()
                .blue()
                .render(week_num, buf);
            day_cells.iter().enumerate().for_each(|(day_index, cell)| {
                if let Some(day) = days_clone.last()
                    && day.name_index == day_index
                {
                    let title = format!(
                        "{}─{}─{}",
                        self.days.len() - days_clone.len() + 1,
                        DAY_NAMES[day_index],
                        day.flags
                            .iter()
                            .map(|ch| [ch, &'─'])
                            .flatten()
                            .collect::<String>()
                    );
                    let block = Block::bordered()
                        .title(title)
                        .bold()
                        .style(Style::default().fg(
                            if Some(self.days.len() - days_clone.len()) == self.current_day {
                                ratatui::style::Color::Red
                            } else if self.days.len() - days_clone.len() == self.selected {
                                ratatui::style::Color::LightGreen
                            } else {
                                ratatui::style::Color::Reset
                            },
                        ))
                        .merge_borders(MergeStrategy::Exact);

                    List::new(day.content.iter().map(|s| ListItem::new(s.clone())))
                        .block(block)
                        .render(*cell, buf);

                    days_clone.pop();
                }
            });
        });
    }
}

fn get_chrono_data(now: NaiveDate) -> Month {
    let month_num = now.month();
    let name = format!("{} {}", now.year(), MONTH_NAMES[month_num as usize - 1]);
    let utc = Utc::now().with_timezone(&Europe::Amsterdam);
    let current_day =
        (utc.year() == now.year() && utc.month() == now.month()).then(|| now.day0() as usize);

    let start_date = NaiveDate::from_ymd_opt(now.year(), month_num, 1).unwrap();
    let first_week = start_date.iso_week().week() as usize;
    let index = (now.year(), month_num);
    let days = start_date
        .iter_days()
        .take_while(|d| d.month() == month_num)
        .enumerate()
        .map(|(i, day)| {
            Day::new(
                (index.0, index.1, i as u32 + 1),
                day.weekday().num_days_from_monday() as usize,
                vec![],
            )
        })
        .collect::<Vec<Day>>();

    Month {
        index,
        name,
        days,
        first_week,
        current_day,
        selected: current_day.unwrap_or(1),
    }
}
