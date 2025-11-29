use std::time::Instant;
use std::{fs, io::Error, time::Duration};

use clap::command;
use ratatui::widgets::ListState;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, poll},
    style::{Color, Style},
    widgets::{Block, Clear, List},
};

#[derive(Debug)]
struct ProcessInfo {
    pid: u32,
    name: Option<String>,
    vmsize: u32,
}

impl ProcessInfo {
    pub fn new(pid: u32) -> Self {
        Self {
            name: None,
            vmsize: 0,
            pid,
        }
    }
}

fn parse_line<'a>(key: &'a str, line: &'a str) -> Option<(&'a str, &'a str)> {
    if line.starts_with(key) {
        if let Some((_, value)) = line.split_once(":") {
            return Some((key, value));
        }
    }
    None
}

fn scan_proc_directory(processes: &mut Vec<ProcessInfo>) -> Result<(), Error> {
    processes.clear();
    for (status, pid) in fs::read_dir("/proc")?
        .filter_map(|e| e.ok()?.file_name().into_string().ok()?.parse::<u32>().ok())
        .filter_map(
            |pid| match fs::read_to_string(format!("/proc/{}/status", pid)) {
                Ok(content) => Some((content, pid)),
                Err(_) => None,
            },
        )
    {
        let mut info = ProcessInfo::new(pid);
        for line in status.lines() {
            if let Some((_, value)) = parse_line("Name", line) {
                info.name = Some(value.trim().to_string());
            }
            if let Some((_, value)) = parse_line("VmSize", line) {
                if let Some(size) = value.split_whitespace().next() {
                    info.vmsize = size.parse::<u32>().unwrap_or(0);
                }
            }
        }
        if info.vmsize > 0 {
            processes.push(info);
        }
    }
    Ok(())
}

fn select_next(state: &mut ListState, processes: &Vec<ProcessInfo>) -> Option<u32> {
    if processes.len() == 0 {
        return None;
    }
    let i = match state.selected() {
        Some(i) => {
            if i >= processes.len() - 1 {
                0
            } else {
                i + 1
            }
        }
        None => 0,
    };
    state.select(Some(i));

    Some(processes[i].pid)
}

fn select_previous(state: &mut ListState, processes: &Vec<ProcessInfo>) -> Option<u32> {
    if processes.len() == 0 {
        return None;
    }
    let i = match state.selected() {
        Some(i) => {
            if i == 0 {
                processes.len() - 1
            } else {
                i - 1
            }
        }
        None => 0,
    };
    state.select(Some(i));
    Some(processes[i].pid)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = command!().get_matches();

    color_eyre::install()?;
    let terminal = ratatui::init();
    let mut state = ListState::default();

    let result = run(terminal, &mut state);
    ratatui::restore();
    result
}

fn run(
    mut terminal: DefaultTerminal,
    state: &mut ListState,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut processes = Vec::with_capacity(100);
    let scan_rate = Duration::from_millis(500);
    let mut last_scan = Instant::now();
    let mut selected_pid: Option<u32> = None;
    loop {
        if last_scan.elapsed() >= scan_rate {
            scan_proc_directory(&mut processes)?;
            processes.sort_by(|a, b| b.vmsize.cmp(&a.vmsize));
            if let Some(pid) = selected_pid {
                if let Some(new_index) = processes.iter().position(|p| p.pid == pid) {
                    state.select(Some(new_index));
                } else {
                    if let Some(index) = state.selected() {
                        if let Some(info) = processes.get(index) {
                            selected_pid = Some(info.pid);
                        } else {
                            selected_pid = None;
                        }
                    }
                }
            }
            last_scan = Instant::now();
        }
        if poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Up => {
                        selected_pid = select_previous(state, &processes);
                    }
                    KeyCode::Down => {
                        selected_pid = select_next(state, &processes);
                    }
                    KeyCode::Char('d') => {
                        if let Some(index) = state.selected() {
                            if let Some(info) = processes.get(index) {
                                if let Ok(_) = kill_process(info.pid) {
                                    processes.remove(index);
                                }
                            }
                        }
                    }
                    KeyCode::Esc => break Ok(()),
                    _ => {}
                }
            }
        }
        terminal.draw(|f| render(f, &processes, state))?;
        terminal.swap_buffers();
    }
}
fn kill_process(pid: u32) -> Result<(), String> {
    // libc::kill(pid, signal) -> 0 on success, -1 on error
    unsafe {
        let result = libc::kill(pid as i32, libc::SIGTERM);
        if result == 0 {
            Ok(())
        } else {
            let err = std::io::Error::last_os_error();
            Err(format!("Failed to kill process {}: {}", pid, err))
        }
    }
}
fn render(frame: &mut Frame, list: &[ProcessInfo], state: &mut ListState) {
    let area = frame.area();
    frame.render_widget(Clear, area);
    let items = list
        .iter()
        .map(|info| {
            format!(
                "{:>6} | {:^20} | {:.2} Mb",
                info.pid,
                info.name.as_ref().unwrap_or(&"(null)".to_string()),
                info.vmsize as f32 / 1024.0
            )
        })
        .collect::<List>();

    let items = items
        .block(Block::bordered().title(" Select: '↓' or '↑'  Kill: 'd' Quit: 'ESC'"))
        .style(Style::new().fg(Color::White).bg(Color::Black))
        .highlight_style(
            Style::new()
                .bg(ratatui::style::Color::Cyan)
                .fg(ratatui::style::Color::White),
        )
        .highlight_symbol(">> "); // Add a marker

    frame.render_stateful_widget(items, area, state);
}
