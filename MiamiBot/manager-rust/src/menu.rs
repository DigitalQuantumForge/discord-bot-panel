use crossterm::event::{self, Event, KeyCode};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, List, ListItem, Paragraph, Row, Table, Wrap};
use ratatui::Terminal;

use crate::config::SERVICE_NAME;
use crate::process::ProcessManager;
use crate::service;

const PURPLE: Color = Color::Rgb(168, 85, 247);
const BORDER_COLOR: Color = Color::Rgb(42, 42, 58);

pub enum MainMenuAction {
    Install,
    Update,
    Control,
    Ping,
    Service,
    Exit,
    None,
}

pub enum ControlAction {
    Start,
    Stop,
    Back,
    None,
}

pub enum ServiceAction {
    Install,
    Uninstall,
    Start,
    Stop,
    Back,
    None,
}

pub fn main_menu(pm: &mut ProcessManager) -> MainMenuAction {
    enable_raw_mode().unwrap();
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen).unwrap();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).unwrap();

    let mut selected: usize = 0;
    let items = vec![
        "Починить или установить зависимости",
        "Обновление зависимостей и бота",
        "Запуск или остановка бота и веб-панели",
        "Проверка бота и веб-панели (PING)",
        "Управление службой Windows",
        "Завершение всех процессов и выход",
    ];

    loop {
        terminal
            .draw(|f| draw_main_menu(f, pm, &items, selected))
            .unwrap();

        if let Event::Key(key) = event::read().unwrap() {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    selected = if selected == 0 {
                        items.len() - 1
                    } else {
                        selected - 1
                    };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    selected = (selected + 1) % items.len();
                }
                KeyCode::Enter => {
                    disable_raw_mode().unwrap();
                    execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                    terminal.show_cursor().unwrap();
                    return match selected {
                        0 => MainMenuAction::Install,
                        1 => MainMenuAction::Update,
                        2 => MainMenuAction::Control,
                        3 => MainMenuAction::Ping,
                        4 => MainMenuAction::Service,
                        5 => MainMenuAction::Exit,
                        _ => MainMenuAction::None,
                    };
                }
                KeyCode::Char('q') | KeyCode::Esc => {
                    disable_raw_mode().unwrap();
                    execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                    terminal.show_cursor().unwrap();
                    return MainMenuAction::Exit;
                }
                _ => {}
            }
        }
    }
}

fn draw_main_menu(f: &mut ratatui::Frame, pm: &mut ProcessManager, items: &[&str], selected: usize) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(2)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(10),
            Constraint::Length(6),
        ])
        .split(f.area());

    let title = Paragraph::new(vec![
        Line::from(Span::styled(
            "╔══════════════════════════════════════════╗",
            Style::default().fg(PURPLE),
        )),
        Line::from(Span::styled(
            "║          MIAMI DISCORD BOT               ║",
            Style::default()
                .fg(PURPLE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "║          ПАНЕЛЬ УПРАВЛЕНИЯ               ║",
            Style::default()
                .fg(PURPLE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "╚══════════════════════════════════════════╝",
            Style::default().fg(PURPLE),
        )),
    ])
    .alignment(Alignment::Center);
    f.render_widget(title, chunks[0]);

    let list_items: Vec<ListItem> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let style = if i == selected {
                Style::default()
                    .fg(Color::White)
                    .bg(PURPLE)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            let prefix = if i == selected { "▸ " } else { "  " };
            let number = format!("[{}] ", i + 1);
            ListItem::new(Line::from(vec![
                Span::styled(prefix, style),
                Span::styled(number, style),
                Span::styled(*item, style),
            ]))
        })
        .collect();

    let list = List::new(list_items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(BORDER_COLOR))
                .title(" Меню "),
        )
        .highlight_style(Style::default().bg(PURPLE));
    f.render_widget(list, chunks[1]);

    let mut status_lines = vec![Line::from(Span::styled(
        " Статус компонентов ",
        Style::default()
            .fg(PURPLE)
            .add_modifier(Modifier::BOLD),
    ))];

    for name in pm.component_names() {
        let (run, pid, _, _) = pm.state(name);
        let label = if run { "РАБОТАЕТ" } else { "ОСТАНОВЛЕН" };
        let color = if run { Color::Green } else { Color::DarkGray };
        let pid_str = pid.map(|p| format!("(PID {p})")).unwrap_or_default();
        status_lines.push(Line::from(vec![
            Span::styled(format!("  {name:<12} "), Style::default()),
            Span::styled(format!("{label:<10}"), Style::default().fg(color)),
            Span::styled(pid_str, Style::default().fg(Color::DarkGray)),
        ]));
    }

    let status = Paragraph::new(status_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_COLOR)),
    );
    f.render_widget(status, chunks[2]);
}

pub fn control_menu(pm: &mut ProcessManager) -> ControlAction {
    enable_raw_mode().unwrap();
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen).unwrap();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).unwrap();

    let mut selected: usize = 0;
    let items = vec![
        "Запустить бота и веб-панель",
        "Остановить бота и веб-панель",
        "Назад",
    ];

    loop {
        terminal
            .draw(|f| draw_control_menu(f, pm, &items, selected))
            .unwrap();

        if let Event::Key(key) = event::read().unwrap() {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    selected = if selected == 0 {
                        items.len() - 1
                    } else {
                        selected - 1
                    };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    selected = (selected + 1) % items.len();
                }
                KeyCode::Enter => {
                    disable_raw_mode().unwrap();
                    execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                    terminal.show_cursor().unwrap();
                    return match selected {
                        0 => ControlAction::Start,
                        1 => ControlAction::Stop,
                        2 => ControlAction::Back,
                        _ => ControlAction::None,
                    };
                }
                KeyCode::Esc => {
                    disable_raw_mode().unwrap();
                    execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                    terminal.show_cursor().unwrap();
                    return ControlAction::Back;
                }
                _ => {}
            }
        }
    }
}

fn draw_control_menu(
    f: &mut ratatui::Frame,
    pm: &mut ProcessManager,
    items: &[&str],
    selected: usize,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(2)
        .constraints([Constraint::Length(4), Constraint::Min(10), Constraint::Length(8)])
        .split(f.area());

    let title = Paragraph::new(vec![
        Line::from(Span::styled(
            "╔══════════════════════════════════╗",
            Style::default().fg(PURPLE),
        )),
        Line::from(Span::styled(
            "║      УПРАВЛЕНИЕ MIAMI BOT        ║",
            Style::default()
                .fg(PURPLE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "╚══════════════════════════════════╝",
            Style::default().fg(PURPLE),
        )),
    ])
    .alignment(Alignment::Center);
    f.render_widget(title, chunks[0]);

    let list_items: Vec<ListItem> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let style = if i == selected {
                Style::default()
                    .fg(Color::White)
                    .bg(PURPLE)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            let prefix = if i == selected { "▸ " } else { "  " };
            ListItem::new(Line::from(vec![
                Span::styled(prefix, style),
                Span::styled(*item, style),
            ]))
        })
        .collect();

    let list = List::new(list_items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_COLOR))
            .title(" Действие "),
    );
    f.render_widget(list, chunks[1]);

    let header = Row::new(vec![
        Cell::from("Компонент").style(Style::default().fg(PURPLE)),
        Cell::from("Статус").style(Style::default().fg(PURPLE)),
        Cell::from("PID").style(Style::default().fg(PURPLE)),
        Cell::from("CPU").style(Style::default().fg(PURPLE)),
        Cell::from("RAM").style(Style::default().fg(PURPLE)),
    ]);

    let rows: Vec<Row> = pm
        .component_names()
        .iter()
        .map(|name| {
            let (run, pid, _, _) = pm.state(name);
            let (cpu, mem) = pid.map(|p| pm.usage(p)).unwrap_or((0.0, 0));
            let status = if run { "РАБОТАЕТ" } else { "ОСТАНОВЛЕН" };
            let status_color = if run { Color::Green } else { Color::DarkGray };
            Row::new(vec![
                Cell::from(*name),
                Cell::from(status).style(Style::default().fg(status_color)),
                Cell::from(pid.map(|p| p.to_string()).unwrap_or_else(|| "—".into())),
                Cell::from(format!("{cpu:.1}%")),
                Cell::from(format!("{} МБ", mem / 1024 / 1024)),
            ])
        })
        .collect();

    let table = Table::new(rows, &[
        Constraint::Percentage(25),
        Constraint::Percentage(20),
        Constraint::Percentage(15),
        Constraint::Percentage(20),
        Constraint::Percentage(20),
    ])
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_COLOR))
            .title(" Компоненты "),
    );
    f.render_widget(table, chunks[2]);
}

pub fn service_menu() -> ServiceAction {
    enable_raw_mode().unwrap();
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen).unwrap();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).unwrap();

    let mut selected: usize = 0;
    let items = vec![
        "Установить как службу Windows",
        "Удалить службу",
        "Запустить службу",
        "Остановить службу",
        "Назад",
    ];

    loop {
        terminal
            .draw(|f| draw_service_menu(f, &items, selected))
            .unwrap();

        if let Event::Key(key) = event::read().unwrap() {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    selected = if selected == 0 {
                        items.len() - 1
                    } else {
                        selected - 1
                    };
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    selected = (selected + 1) % items.len();
                }
                KeyCode::Enter => {
                    disable_raw_mode().unwrap();
                    execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                    terminal.show_cursor().unwrap();
                    return match selected {
                        0 => ServiceAction::Install,
                        1 => ServiceAction::Uninstall,
                        2 => ServiceAction::Start,
                        3 => ServiceAction::Stop,
                        4 => ServiceAction::Back,
                        _ => ServiceAction::None,
                    };
                }
                KeyCode::Esc => {
                    disable_raw_mode().unwrap();
                    execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                    terminal.show_cursor().unwrap();
                    return ServiceAction::Back;
                }
                _ => {}
            }
        }
    }
}

fn draw_service_menu(f: &mut ratatui::Frame, items: &[&str], selected: usize) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(2)
        .constraints([Constraint::Length(4), Constraint::Min(10), Constraint::Length(6)])
        .split(f.area());

    let title = Paragraph::new(vec![
        Line::from(Span::styled(
            "╔══════════════════════════════════════════╗",
            Style::default().fg(PURPLE),
        )),
        Line::from(Span::styled(
            "║          УПРАВЛЕНИЕ СЛУЖБОЙ              ║",
            Style::default()
                .fg(PURPLE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "╚══════════════════════════════════════════╝",
            Style::default().fg(PURPLE),
        )),
    ])
    .alignment(Alignment::Center);
    f.render_widget(title, chunks[0]);

    let list_items: Vec<ListItem> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let style = if i == selected {
                Style::default()
                    .fg(Color::White)
                    .bg(PURPLE)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            let prefix = if i == selected { "▸ " } else { "  " };
            ListItem::new(Line::from(vec![
                Span::styled(prefix, style),
                Span::styled(*item, style),
            ]))
        })
        .collect();

    let list = List::new(list_items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_COLOR))
            .title(" Служба Windows "),
    );
    f.render_widget(list, chunks[1]);

    let svc_status = service::service_status().unwrap_or_else(|| "НЕ УСТАНОВЛЕНА".into());
    let exists = service::service_exists();
    let status_color = if exists {
        if svc_status == "RUNNING" {
            Color::Green
        } else {
            Color::Yellow
        }
    } else {
        Color::Red
    };

    let info = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("Служба: ", Style::default().fg(Color::Gray)),
            Span::styled(SERVICE_NAME, Style::default().fg(PURPLE)),
        ]),
        Line::from(vec![
            Span::styled("Статус: ", Style::default().fg(Color::Gray)),
            Span::styled(svc_status, Style::default().fg(status_color)),
        ]),
        Line::from(vec![
            Span::styled("Установлена: ", Style::default().fg(Color::Gray)),
            Span::styled(
                if exists { "Да" } else { "Нет" },
                Style::default().fg(if exists { Color::Green } else { Color::Red }),
            ),
        ]),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_COLOR))
            .title(" Информация "),
    );
    f.render_widget(info, chunks[2]);
}

pub fn show_result(title: &str, messages: &[String], success: bool) {
    enable_raw_mode().unwrap();
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen).unwrap();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).unwrap();

    loop {
        terminal
            .draw(|f| draw_result(f, title, messages, success))
            .unwrap();

        if let Event::Key(key) = event::read().unwrap() {
            if matches!(key.code, KeyCode::Enter | KeyCode::Char('q') | KeyCode::Esc) {
                disable_raw_mode().unwrap();
                execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                terminal.show_cursor().unwrap();
                return;
            }
        }
    }
}

fn draw_result(f: &mut ratatui::Frame, title: &str, messages: &[String], success: bool) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(2)
        .constraints([Constraint::Length(4), Constraint::Min(10), Constraint::Length(3)])
        .split(f.area());

    let title_color = if success { Color::Green } else { Color::Red };
    let title_widget = Paragraph::new(vec![
        Line::from(Span::styled(
            "╔══════════════════════════════════════════╗",
            Style::default().fg(title_color),
        )),
        Line::from(Span::styled(
            format!("║{title:^42}║"),
            Style::default()
                .fg(title_color)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "╚══════════════════════════════════════════╝",
            Style::default().fg(title_color),
        )),
    ])
    .alignment(Alignment::Center);
    f.render_widget(title_widget, chunks[0]);

    let lines: Vec<Line> = messages
        .iter()
        .map(|m| {
            let color = if m.starts_with("✓") || m.starts_with("✅") {
                Color::Green
            } else if m.starts_with("✗") || m.starts_with("❌") || m.starts_with("⚠") {
                Color::Red
            } else if m.starts_with("→") {
                PURPLE
            } else {
                Color::Gray
            };
            Line::from(Span::styled(m.clone(), Style::default().fg(color)))
        })
        .collect();

    let content = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(BORDER_COLOR)),
        )
        .wrap(Wrap { trim: false });
    f.render_widget(content, chunks[1]);

    let hint = Paragraph::new(Line::from(Span::styled(
        " Нажмите Enter для продолжения ",
        Style::default().fg(Color::DarkGray),
    )))
    .alignment(Alignment::Center);
    f.render_widget(hint, chunks[2]);
}

pub fn show_ping(
    bot_online: bool,
    gateway: &str,
    latency: Option<u64>,
    panel_online: bool,
    http_status: u16,
    resp_ms: u64,
    errors: &[String],
) {
    enable_raw_mode().unwrap();
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen).unwrap();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).unwrap();

    loop {
        terminal
            .draw(|f| {
                draw_ping(
                    f,
                    bot_online,
                    gateway,
                    latency,
                    panel_online,
                    http_status,
                    resp_ms,
                    errors,
                )
            })
            .unwrap();

        if let Event::Key(key) = event::read().unwrap() {
            if matches!(key.code, KeyCode::Enter | KeyCode::Char('q') | KeyCode::Esc) {
                disable_raw_mode().unwrap();
                execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
                terminal.show_cursor().unwrap();
                return;
            }
        }
    }
}

fn draw_ping(
    f: &mut ratatui::Frame,
    bot_online: bool,
    gateway: &str,
    latency: Option<u64>,
    panel_online: bool,
    http_status: u16,
    resp_ms: u64,
    errors: &[String],
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(2)
        .constraints([Constraint::Length(4), Constraint::Min(10), Constraint::Length(3)])
        .split(f.area());

    let title = Paragraph::new(vec![
        Line::from(Span::styled(
            "╔══════════════════════════════════════════╗",
            Style::default().fg(PURPLE),
        )),
        Line::from(Span::styled(
            "║          MIAMI BOT STATUS                ║",
            Style::default()
                .fg(PURPLE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "╚══════════════════════════════════════════╝",
            Style::default().fg(PURPLE),
        )),
    ])
    .alignment(Alignment::Center);
    f.render_widget(title, chunks[0]);

    let bot_status = if bot_online { "ONLINE" } else { "OFFLINE" };
    let bot_color = if bot_online { Color::Green } else { Color::Red };
    let panel_status = if panel_online { "ONLINE" } else { "OFFLINE" };
    let panel_color = if panel_online { Color::Green } else { Color::Red };
    let lat_str = latency.map(|v| format!("{v} ms")).unwrap_or_else(|| "—".into());
    let http_str = if http_status == 0 {
        "—".into()
    } else {
        http_status.to_string()
    };
    let resp_str = if resp_ms == 0 && !panel_online {
        "—".into()
    } else {
        format!("{resp_ms} ms")
    };

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Discord Bot:      ", Style::default().fg(Color::Gray)),
            Span::styled(bot_status, Style::default().fg(bot_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  Discord Gateway:  ", Style::default().fg(Color::Gray)),
            Span::styled(gateway, Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("  Discord Latency:  ", Style::default().fg(Color::Gray)),
            Span::styled(lat_str, Style::default().fg(Color::White)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Web Panel:        ", Style::default().fg(Color::Gray)),
            Span::styled(panel_status, Style::default().fg(panel_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  HTTP Status:      ", Style::default().fg(Color::Gray)),
            Span::styled(http_str, Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("  Response Time:    ", Style::default().fg(Color::Gray)),
            Span::styled(resp_str, Style::default().fg(Color::White)),
        ]),
    ];

    let mut all_lines = lines;
    if !errors.is_empty() {
        all_lines.push(Line::from(""));
        for e in errors {
            all_lines.push(Line::from(Span::styled(
                format!("  ⚠ {e}"),
                Style::default().fg(Color::Yellow),
            )));
        }
    }

    let content = Paragraph::new(all_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_COLOR)),
    );
    f.render_widget(content, chunks[1]);

    let hint = Paragraph::new(Line::from(Span::styled(
        " Нажмите Enter для продолжения ",
        Style::default().fg(Color::DarkGray),
    )))
    .alignment(Alignment::Center);
    f.render_widget(hint, chunks[2]);
}

pub fn resource_monitor_screen(limits: &crate::resource::ResourceLimits) {
    enable_raw_mode().unwrap();
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen).unwrap();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).unwrap();

    let mut monitor = crate::resource::ResourceMonitor::new(limits.clone());
    let target_names = vec!["bot.main", "uvicorn", "panel.app"];

    loop {
        let procs = monitor.tick(&target_names);

        terminal
            .draw(|f| draw_resource_monitor(f, &procs, limits))
            .unwrap();

        if event::poll(std::time::Duration::from_millis(1000)).unwrap() {
            if let Event::Key(key) = event::read().unwrap() {
                if matches!(key.code, KeyCode::Char('q') | KeyCode::Esc) {
                    break;
                }
            }
        }
    }

    disable_raw_mode().unwrap();
    execute!(terminal.backend_mut(), LeaveAlternateScreen).unwrap();
    terminal.show_cursor().unwrap();
}

fn draw_resource_monitor(
    f: &mut ratatui::Frame,
    procs: &[(String, f32, u64)],
    limits: &crate::resource::ResourceLimits,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(2)
        .constraints([Constraint::Length(4), Constraint::Min(10), Constraint::Length(3)])
        .split(f.area());

    let title = Paragraph::new(vec![
        Line::from(Span::styled(
            "╔══════════════════════════════════════════╗",
            Style::default().fg(PURPLE),
        )),
        Line::from(Span::styled(
            "║       МОНИТОРИНГ РЕСУРСОВ                ║",
            Style::default()
                .fg(PURPLE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "╚══════════════════════════════════════════╝",
            Style::default().fg(PURPLE),
        )),
    ])
    .alignment(Alignment::Center);
    f.render_widget(title, chunks[0]);

    let header = Row::new(vec![
        Cell::from("Процесс").style(Style::default().fg(PURPLE)),
        Cell::from("CPU %").style(Style::default().fg(PURPLE)),
        Cell::from("RAM МБ").style(Style::default().fg(PURPLE)),
    ]);

    let rows: Vec<Row> = procs
        .iter()
        .map(|(name, cpu, mem)| {
            let cpu_color = if *cpu > limits.suspend_threshold {
                Color::Red
            } else if *cpu > limits.max_cpu_percent {
                Color::Yellow
            } else {
                Color::Green
            };
            Row::new(vec![
                Cell::from(name.as_str()),
                Cell::from(format!("{cpu:.1}%")).style(Style::default().fg(cpu_color)),
                Cell::from(format!("{}", mem / 1024 / 1024)),
            ])
        })
        .collect();

    let table = Table::new(rows, &[
        Constraint::Percentage(50),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
    ])
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_COLOR))
            .title(format!(
                " Процессы (порог: {}%, интервал: {}с) ",
                limits.suspend_threshold, limits.check_interval_secs
            )),
    );
    f.render_widget(table, chunks[1]);

    let hint = Paragraph::new(Line::from(Span::styled(
        " q / Esc — выход ",
        Style::default().fg(Color::DarkGray),
    )))
    .alignment(Alignment::Center);
    f.render_widget(hint, chunks[2]);
}