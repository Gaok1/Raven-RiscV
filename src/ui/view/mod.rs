use ratatui::{
    Frame,
    prelude::*,
    widgets::{Block, Paragraph},
};

pub(super) use super::app::{App, EditorMode, MemRegion, RunButton, Tab};
pub(super) use super::editor::Editor;
use crate::ui::theme;
use crate::ui::view::components::layout;
use crate::ui::view::components::overlay::{self, OverlayStyle};
use crate::ui::view::components::{ControlState, Toolbar};

pub(crate) mod cache;
pub(crate) mod components;
pub mod docs;
mod editor;
pub(crate) mod guide;
mod path_input_overlay;
pub(crate) mod pipeline;
pub(crate) mod run;
mod settings;
mod splash;
pub(crate) mod style;
mod threads;
pub(crate) mod tlb;

use cache::render_cache;
use docs::render_docs;
pub(crate) use editor::{
    EditorActionBtn, build_editor_action_bar, build_file_tab_bar, editor_actions_origin,
    editor_actions_row, editor_chunks, editor_file_tabs_origin, editor_file_tabs_row,
};
use editor::{render_editor, render_editor_header};
use path_input_overlay::render_path_input;
use pipeline::render_pipeline;
use run::render_run;
use settings::render_settings;
use splash::render_splash;
use tlb::render_tlb_tab;

/// Width of the ` ? Help ` pill in the top-right of the tab row.
pub(crate) const HELP_BTN_W: u16 = 8;

pub fn ui(f: &mut Frame, app: &App) {
    if let Some(started) = app.splash_start {
        render_splash(
            f,
            started,
            app.architecture.descriptor(),
            app.session.mem_size,
        );
        return;
    }

    // Apply app-wide dark background
    f.render_widget(
        Block::default().style(Style::default().bg(theme::BG)),
        f.area(),
    );

    let size = f.area();
    let chunks = layout::app_frame_chunks(size);

    // Tab bar: tabs on left, [?] help button on right
    let tab_row = chunks[0];
    let help_btn_w = HELP_BTN_W;
    let tabs_area = Rect::new(
        tab_row.x,
        tab_row.y,
        tab_row.width.saturating_sub(help_btn_w),
        tab_row.height,
    );
    let help_btn_area = Rect::new(
        tab_row.x + tab_row.width.saturating_sub(help_btn_w),
        tab_row.y,
        help_btn_w,
        tab_row.height,
    );

    let tutorial_targets_tabbar = app.tutorial.active && {
        use crate::ui::tutorial::get_steps;
        let steps = get_steps(app.tutorial.tab);
        steps
            .get(app.tutorial.step_idx)
            .and_then(|s| (s.target)(size, app))
            .map(|r| r.height <= 3 && r.y == tab_row.y)
            .unwrap_or(false)
    };
    render_main_tab_bar(f, tabs_area, app, tutorial_targets_tabbar);

    // The help button. A bordered box holding `[?]` wore the same chrome as the
    // boxes that hold data, so it read as a footnote marker rather than a
    // control. It is now the one filled surface on the screen, with the word
    // spelled out — see `style::button`.
    f.render_widget(
        Paragraph::new(style::button_span("? Help", app.help_open, app.hover_help)),
        help_btn_area,
    );

    match app.tab {
        Tab::Editor => {
            let (header, body) = editor::editor_chunks(chunks[1]);
            render_editor_header(f, header, app);
            render_editor(f, body, app);
        }
        Tab::Run => render_run(f, chunks[1], app),
        Tab::Cache => render_cache(f, chunks[1], app),
        Tab::Tlb => render_tlb_tab(f, chunks[1], app),
        Tab::Pipeline => render_pipeline(f, chunks[1], app),
        Tab::Threads => threads::render_threads(f, chunks[1], app),
        Tab::Docs => render_docs(f, chunks[1], app),
        Tab::Settings => render_settings(f, chunks[1], app),
    }

    let footer_line = match app.tab {
        Tab::Editor => {
            let mode = match app.mode {
                EditorMode::Insert => "INSERT",
                EditorMode::Command => "COMMAND",
            };
            let mut line = style::hint_bar(&[
                ("ctrl+p", "open"),
                ("ctrl+o", "add file"),
                ("ctrl+s", "save"),
                ("ctrl+z", "undo"),
                ("ctrl+f", "find"),
                ("ctrl+g", "goto"),
                ("ctrl+/", "comment"),
                ("?", "help"),
            ]);
            line.spans.insert(0, Span::styled("  │  ", style::label()));
            line.spans.insert(0, Span::styled(mode, style::key()));
            line
        }
        Tab::Run => style::hint_bar(&[
            ("s", "step"),
            ("r", "restart"),
            ("p/space", "run/pause"),
            ("f", "speed"),
            ("v", "sidebar"),
            ("k", "region"),
            ("tab", "bank"),
            ("ctrl+f", "jump ram"),
            ("ctrl+g", "label"),
            ("?", "help"),
        ]),
        Tab::Pipeline => {
            if let Some(ref err) = app.run.pipeline_view().status_error {
                Line::from(Span::styled(format!("✗  {err}"), style::danger()))
            } else if let Some(ref ok) = app.run.pipeline_view().status_msg {
                Line::from(Span::styled(format!("✓  {ok}"), style::success()))
            } else {
                style::hint_bar(&[
                    ("s", "step"),
                    ("p/space", "run/pause"),
                    ("r", "reset"),
                    ("f", "speed"),
                    ("tab", "subtab"),
                    ("↑/↓", "settings"),
                    ("ctrl+e/l", "settings"),
                    ("ctrl+r", "results"),
                    ("?", "help"),
                ])
            }
        }
        Tab::Cache => {
            if let Some(ref err) = app.cache.config_error {
                Line::from(Span::styled(format!("✗  {err}"), style::danger()))
            } else if let Some(ref ok) = app.cache.config_status {
                Line::from(Span::styled(format!("✓  {ok}"), style::success()))
            } else {
                style::hint_bar(&[
                    ("tab", "subtabs"),
                    ("ctrl+e", "export config"),
                    ("ctrl+l", "import config"),
                    ("ctrl+r", "results"),
                    ("?", "help"),
                ])
            }
        }
        Tab::Threads => style::hint_bar(&[
            ("s", "step"),
            ("p/space", "run/pause"),
            ("x", "force switch"),
            ("enter", "put on core"),
            ("↑/↓", "thread"),
            ("[/]", "core"),
            ("r", "restart"),
            ("click", "select"),
            ("?", "help"),
        ]),
        Tab::Docs => style::hint_bar(&[
            ("ctrl+f", "search"),
            ("←/→", "filter"),
            ("space", "toggle filter"),
            ("↑/↓", "scroll"),
            ("pgup/pgdn", "fast scroll"),
            ("l", "language"),
            ("?", "help"),
        ]),
        Tab::Settings => style::hint_bar(&[
            ("↑/↓", "navigate"),
            ("enter", "edit/toggle"),
            ("esc", "cancel"),
            ("click", "toggle bool"),
            ("tab", "next field"),
            ("?", "help"),
        ]),
        Tab::Tlb => {
            use crate::ui::app::VmSubtab;
            if let Some(ref err) = app.tlb.config_error {
                Line::from(Span::styled(format!("✗  {err}"), style::danger()))
            } else if let Some(ref ok) = app.tlb.config_status {
                Line::from(Span::styled(format!("✓  {ok}"), style::success()))
            } else if app.tlb.map_query.is_some() {
                style::hint_bar(&[
                    ("0-9 a-f", "address"),
                    ("enter", "trace it"),
                    ("esc", "cancel"),
                ])
            } else if app.tlb.edit.is_some() {
                style::hint_bar(&[
                    ("0-9", "value"),
                    ("enter", "keep"),
                    ("esc", "drop"),
                    ("tab", "next field"),
                ])
            } else {
                let specific: &[(&str, &str)] = match app.tlb.vm_subtab {
                    VmSubtab::Walk => &[
                        ("←/→", "older/newer"),
                        ("v", "follow kind"),
                        ("1/2/3", "all/misses/faults"),
                    ],
                    VmSubtab::Tlb => &[("arrows", "move")],
                    VmSubtab::Map => &[
                        ("↑/↓", "entry"),
                        ("→/enter", "open"),
                        ("←", "back"),
                        ("/", "go to address"),
                    ],
                    VmSubtab::Stats => &[("s", "snapshot"), ("enter", "open"), ("d", "delete")],
                    VmSubtab::Config => &[("m", "mode"), ("e", "edit number")],
                };
                let mut hints: Vec<(&str, &str)> = vec![("tab", "subtab")];
                if app.tlb.vm_subtab != VmSubtab::Stats {
                    hints.push(("s", "next translation"));
                }
                hints.extend_from_slice(specific);
                hints.extend_from_slice(&[("g", "current access"), ("p", "run/pause"), ("?", "guide")]);
                style::hint_bar(&hints)
            }
        }
    };

    f.render_widget(Paragraph::new(footer_line), chunks[2]);

    if app.show_exit_popup {
        render_exit_popup(f, size);
    }

    if app.help_open {
        render_help_popup(f, size, app);
    }

    if app.editor.elf_prompt_open && matches!(app.tab, Tab::Editor) {
        render_elf_prompt(f, size, app);
    }

    render_path_input(f, size, app);

    if app.guide.open {
        guide::render_guide(f, size, app);
    }

    if app.tutorial.active {
        crate::ui::tutorial::render::render_tutorial_overlay(f, size, app);
    }
}

/// The top navigation tab bar as a [`Toolbar`] keyed by [`Tab`] (gap 2, each
/// label padded ` x `). Shared by the renderer and `input::mouse` so the click
/// targets follow the labels. The selected tab lights up in ACCENT (and is also
/// underlined below).
pub(crate) fn build_main_tab_bar(app: &App) -> Toolbar<Tab> {
    let mut bar = Toolbar::with_gap(2);
    for &tab in app.visible_tabs().iter() {
        bar.value(
            tab,
            &format!(" {} ", tab.label()),
            ControlState::chip(tab == app.tab, Some(tab) == app.hover_tab),
            theme::ACCENT,
        );
    }
    bar
}

fn render_main_tab_bar(f: &mut Frame, area: Rect, app: &App, tutorial_targeted: bool) {
    let bar = build_main_tab_bar(app);

    let mut labels: Vec<Span<'static>> = vec![Span::raw(" ")];
    labels.extend(bar.spans());

    // One rule, with a heavy segment under the active tab, instead of an
    // underline row *and* a separator row below it. The indicator's columns come
    // from the bar's own layout, so it cannot drift off the label it marks.
    let sep_style = if tutorial_targeted {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(theme::BORDER)
    };
    let width = area.width as usize;
    let active = bar
        .cells()
        .find(|(tab, _, _)| *tab == app.tab)
        .map(|(_, start, end)| (start as usize + 1, end as usize + 1));

    let rule = match active {
        // `+1` for the leading space the labels row starts with.
        Some((start, end)) if end <= width => vec![
            Span::styled("─".repeat(start), sep_style),
            Span::styled(
                "━".repeat(end - start),
                Style::default()
                    .fg(theme::ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("─".repeat(width - end), sep_style),
        ],
        _ => vec![Span::styled("─".repeat(width), sep_style)],
    };

    f.render_widget(
        Paragraph::new(vec![Line::from(labels), Line::from(rule)]),
        area,
    );
}

fn render_exit_popup(f: &mut Frame, area: Rect) {
    let popup = centered_rect(area.width / 3, area.height / 4, area);
    let inner = overlay::overlay(
        f,
        popup,
        OverlayStyle::new(theme::DANGER, Span::styled("Confirm Exit", style::danger())),
    );
    let lines = vec![
        Line::raw("Do you wish to exit?"),
        Line::raw("Check your code is saved before exiting."),
        Line::raw(""),
        // A badge already carries a filled surface, so the brackets around the
        // word were saying "keyboard key" over something that is plainly a
        // button. The keys go beside them, written the one way keys are written.
        Line::from({
            let mut spans = vec![
                style::badge(" Exit ", style::Badge::Danger),
                Span::raw(" "),
            ];
            spans.extend(style::key_hint("enter", ""));
            spans.push(Span::raw("   "));
            spans.push(style::badge(" Cancel ", style::Badge::Accent));
            spans.push(Span::raw(" "));
            spans.extend(style::key_hint("esc", ""));
            spans
        }),
    ];
    let para = Paragraph::new(lines).alignment(Alignment::Center);
    f.render_widget(para, inner);
}

// ── ELF prompt popup ─────────────────────────────────────────────────────────

pub(super) const ELF_BTN_CANCEL: &str = "[ Cancel ]";
pub(super) const ELF_BTN_EDIT: &str = "[ Edit opcodes ]";
pub(super) const ELF_BTN_DISCARD: &str = "[ Discard ELF ]";
pub(super) const ELF_POPUP_W: u16 = 62;
pub(super) const ELF_POPUP_H: u16 = 8;
pub(super) const ELF_BTN_ROW: u16 = 4; // inner_y of the button row (0-indexed)

fn render_elf_prompt(f: &mut Frame, area: Rect, app: &App) {
    let popup_w = ELF_POPUP_W.min(area.width.saturating_sub(4));
    let popup = centered_rect(popup_w, ELF_POPUP_H, area);

    let btn_y = popup.y + 1 + ELF_BTN_ROW; // absolute row of the button line
    let inner_w = popup_w.saturating_sub(2);

    // Compute absolute x positions for each button (left-padded to center all three)
    const GAP: u16 = 2;
    let total_btns = ELF_BTN_CANCEL.len() as u16
        + GAP
        + ELF_BTN_EDIT.len() as u16
        + GAP
        + ELF_BTN_DISCARD.len() as u16;
    let btn_x0 = popup.x + 1 + inner_w.saturating_sub(total_btns) / 2;

    let btn = |label: &str, x: u16| {
        let hovered =
            app.mouse_y == btn_y && app.mouse_x >= x && app.mouse_x < x + label.len() as u16;
        let kind = if hovered {
            style::Badge::Accent
        } else {
            style::Badge::Idle
        };
        style::badge(label, kind)
    };

    let x_cancel = btn_x0;
    let x_edit = x_cancel + ELF_BTN_CANCEL.len() as u16 + GAP;
    let x_discard = x_edit + ELF_BTN_EDIT.len() as u16 + GAP;

    let inner = overlay::overlay(
        f,
        popup,
        OverlayStyle::new(
            theme::PAUSED,
            Span::styled(" ELF Binary ", style::warning().bold()),
        ),
    );

    let lines = vec![
        Line::raw(""),
        Line::raw("An ELF binary is loaded — the editor is read-only."),
        Line::raw("How would you like to proceed?"),
        Line::raw(""),
        Line::from(vec![
            Span::raw(" ".repeat(inner_w.saturating_sub(total_btns) as usize / 2)),
            btn(ELF_BTN_CANCEL, x_cancel),
            Span::raw("  "),
            btn(ELF_BTN_EDIT, x_edit),
            Span::raw("  "),
            btn(ELF_BTN_DISCARD, x_discard),
        ]),
        Line::raw(""),
        Line::from(vec![
            Span::styled("  Esc", style::label()),
            Span::styled(" = Cancel", style::label()),
        ]),
    ];

    f.render_widget(Paragraph::new(lines), inner);
}

// ── Help popup ───────────────────────────────────────────────────────────────

fn render_help_popup(f: &mut Frame, area: Rect, app: &App) {
    let popup = help_popup_rect(area, app);
    let pages = help_pages(app.tab);
    let total = pages.len();
    let page = app.help_page.min(total.saturating_sub(1));
    let content = &pages[page];

    let tab_label = app.tab.label();
    let title = if total > 1 {
        format!("Help — {tab_label}  [{}/{total}]", page + 1)
    } else {
        format!("Help — {tab_label}")
    };

    let inner = overlay::overlay(
        f,
        popup,
        OverlayStyle::new(
            theme::ACCENT,
            Span::styled(title, Style::default().fg(theme::ACCENT).bold()),
        ),
    );

    let mut lines = help_lines(content, inner.width);

    if total > 1 {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled("← → ", style::label()),
            Span::styled(format!("page {}/{total}   ", page + 1), style::label()),
            Span::styled("Esc", style::label()),
            Span::styled(" close", style::label()),
        ]));
    } else {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled("Esc", style::label()),
            Span::styled(" close", style::label()),
        ]));
    }

    f.render_widget(Paragraph::new(lines), inner);
}

pub(crate) fn help_button_area(area: Rect) -> Rect {
    let chunks = layout::app_frame_chunks(area);
    let tab_row = chunks[0];
    // Only the row the pill is drawn on: a 3-row hitbox meant hovering the rule
    // underneath lit the button up.
    Rect::new(
        tab_row.x + tab_row.width.saturating_sub(HELP_BTN_W),
        tab_row.y,
        HELP_BTN_W,
        1,
    )
}

pub(crate) fn help_popup_rect(area: Rect, app: &App) -> Rect {
    let pages = help_pages(app.tab);
    let total = pages.len();
    let page = app.help_page.min(total.saturating_sub(1));
    let content = &pages[page];

    let popup_w = 64u16.min(area.width.saturating_sub(2));
    let rows = help_lines(content, popup_w.saturating_sub(2)).len() as u16;
    let popup_h = (rows + 5).min(area.height.saturating_sub(4));
    let anchor = help_button_area(area);
    best_popup_rect(anchor, popup_w, popup_h, area)
}

type HelpEntry = (&'static str, &'static str);

/// Columns of the key column in the help popup, its trailing gap included.
const HELP_KEY_W: usize = 19;

/// The help rows, each description wrapped under itself at `width`, so a long
/// one reads in full instead of running off the popup.
fn help_lines(content: &[HelpEntry], width: u16) -> Vec<Line<'static>> {
    let room = usize::from(width).saturating_sub(HELP_KEY_W).max(16);
    let mut lines = Vec::new();
    for (key, desc) in content {
        if key.is_empty() {
            lines.push(Line::from(""));
            continue;
        }
        let mut rows: Vec<String> = Vec::new();
        let mut row = String::new();
        for word in desc.split_whitespace() {
            let needed = row.chars().count() + usize::from(!row.is_empty()) + word.chars().count();
            if !row.is_empty() && needed > room {
                rows.push(std::mem::take(&mut row));
            }
            if !row.is_empty() {
                row.push(' ');
            }
            row.push_str(word);
        }
        rows.push(row);
        for (i, text) in rows.into_iter().enumerate() {
            let key = if i == 0 { *key } else { "" };
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{key:<w$} ", w = HELP_KEY_W - 1),
                    Style::default().fg(theme::LABEL_Y).bold(),
                ),
                Span::styled(text, style::value()),
            ]));
        }
    }
    lines
}

fn help_pages(tab: Tab) -> Vec<Vec<HelpEntry>> {
    match tab {
        Tab::Run => vec![
            vec![
                ("[s]", "step one instruction"),
                ("[r]", "restart simulation"),
                ("[p] / [Space]", "run / pause toggle"),
                ("Core [[]/]]", "select which core/hart runtime to observe"),
                ("[f]", "cycle execution speed (1x → 2x → 4x → 8x → GO)"),
                ("[v]", "cycle sidebar: RAM → REGS → Dyn"),
                ("[k]", "cycle RAM region: DATA → STACK → R/W → HEAP"),
                ("[Tab] REGS", "toggle integer / float register bank"),
                ("[F9]", "toggle breakpoint at hovered / PC"),
                ("", ""),
                ("[Ctrl+f]", "jump RAM view to address (type hex, live)"),
                (
                    "[Ctrl+g]",
                    "jump instruction view to label (type name, live)",
                ),
                ("[t]", "toggle instruction trace panel"),
                ("[e]", "toggle execution count display (×N)"),
                ("[y]", "toggle instruction type badge ([R],[I]…)"),
                ("[Ctrl+↑/↓]", "scroll console"),
                ("[↑/↓]", "scroll memory or registers"),
                ("[click]", "select instruction / register"),
                ("[2×click/right]", "edit instruction word in place"),
                ("[drag]", "resize sidebar / instruction panels"),
            ],
            vec![
                (
                    "Hart",
                    "hardware thread currently bound to the selected core",
                ),
                ("Status [FREE]", "no hart on this core yet"),
                ("[P] register", "pin / unpin register in sidebar"),
                ("[↑/↓] REGS", "navigate register list"),
                ("[↑/↓] RAM", "scroll memory view"),
                ("", ""),
                ("[Dyn] STORE", "sidebar → RAM centered on written address"),
                ("[Dyn] LOAD/ALU", "sidebar → register bank (result visible)"),
                ("[R/W]", "still RAM view; follows last LOAD/STORE address"),
                ("", ""),
                ("Count [ON/OFF]", "show/hide exec count heat map"),
                ("Type [ON/OFF]", "show/hide instruction type badge"),
                ("Speed [1x…GO]", "execution speed control"),
                ("State [RUN]", "pause / resume execution"),
                ("Region [DATA]", "cycle: Data → Stack → R/W → Heap"),
                ("Bytes [4B]", "bytes per memory row"),
                ("Format [HEX]", "display format: HEX / DEC / STR"),
                ("Sign [SGN]", "signed / unsigned display (DEC mode)"),
            ],
        ],
        Tab::Editor => vec![vec![
            ("[Esc]", "switch to Command mode (click editor to return)"),
            ("[Ctrl+Enter]", "assemble and switch to Run"),
            (
                "[Ctrl+n]",
                "new file tab (files assemble together, in tab order)",
            ),
            ("[click tab]", "switch file — 2×click renames, [✕] deletes"),
            ("[Ctrl+e]", "toggle inline encoding display"),
            ("[Ctrl+z]", "undo"),
            ("[Ctrl+y]", "redo"),
            ("[Ctrl+/]", "toggle line comment"),
            ("[F2]", "toggle address hints"),
            ("[F12]", "go to label definition"),
            (
                "[#! text]",
                "visible runtime annotation attached to an instruction",
            ),
            (
                "[##! text]",
                "runtime block comment shown above the next instruction",
            ),
            ("[Ctrl+f]", "open find bar"),
            ("[Ctrl+h]", "open find & replace bar"),
            ("[Ctrl+g]", "goto line number"),
            ("[Ctrl+w]", "select word at cursor"),
            ("[Ctrl+p]", "open a program: the file replaces every tab"),
            ("[Ctrl+o]", "add a file: one more tab, built with the others"),
            ("[Ctrl+s]", "export / save file"),
            ("", ""),
            ("[Ctrl+a]", "select all"),
            ("[Ctrl+c]", "copy selection"),
            ("[Ctrl+v]", "paste"),
            ("[Ctrl+x]", "cut selection"),
        ]],
        Tab::Cache => vec![vec![
            ("[Tab]", "cycle subtabs: Stats → View → Coherence → Settings"),
            ("Core [[]/]]", "select which core/hart to observe"),
            ("[r]", "restart simulation"),
            ("[p] / [Space]", "run / pause toggle"),
            ("[s] View", "step one instruction"),
            ("[s] Stats", "capture snapshot of current cache statistics"),
            ("[d] Stats", "delete selected snapshot"),
            ("[Enter] Stats", "inspect selected snapshot"),
            ("[v]", "cycle sidebar view: RAM → REGS → Dyn"),
            ("[k]", "cycle RAM region: DATA → STACK → R/W → HEAP"),
            ("[f]", "cycle speed: 1x → 2x → 4x → 8x → GO"),
            ("[e]", "toggle exec count display"),
            ("[y]", "toggle instruction type badge"),
            ("[i]", "scope → I-Cache (Stats/View)"),
            ("[d]", "scope → D-Cache (Stats/View)"),
            ("[b]", "scope → Both (Stats/View)"),
            ("[+/-]", "add / remove extra cache level"),
            ("", ""),
            (
                "[m] View",
                "cycle cell data format: HEX → DEC-U → DEC-S → FLOAT",
            ),
            ("[g] View", "cycle byte grouping: 1B → 2B → 4B"),
            ("[t] View", "cycle address view: block base ↔ off|idx|tag"),
            (
                "Coherence",
                "each core's bus traffic, line states and recent bus requests (Settings → coherence)",
            ),
            (
                "[↑/↓] View",
                "scroll the active cache panel; in Both mode this follows the focused panel",
            ),
            ("[←/→] View", "horizontal scroll for the active cache panel"),
            (
                "Stats total",
                "Program total uses the same global clock as Pipeline when pipeline is enabled",
            ),
            (
                "I/D/L2/L3 svc",
                "service cycles are level-local cache work, not slices of program total",
            ),
            (
                "Hit rate History",
                "updates on each sequential step or pipeline commit",
            ),
            ("[Ctrl+e]", "export cache config (.fcache)"),
            ("[Ctrl+l]", "import cache config (.fcache)"),
            ("[Ctrl+r]", "export simulation results (.fstats / .csv)"),
        ]],
        Tab::Threads => vec![vec![
            ("[s]", "step one tick: every core runs one instruction (or cycle)"),
            ("[p] / [Space]", "run / pause"),
            ("[x]", "force a context switch on the selected core, as a timer interrupt would"),
            ("[Enter]", "put the selected (ready) thread on the selected core now"),
            ("[↑/↓] [←/→]", "select a thread; its context shows below"),
            ("[[] / []]", "select a core (click a core card too)"),
            ("[r] / [f]", "restart / execution speed"),
            ("", ""),
            ("CPU", "one card per core: the thread on it, its quantum, who had the core before"),
            (
                "READY QUEUE",
                "who waits for a core, next first, with the pc and sp each one saved; under priority the most urgent goes next, first come first among equals",
            ),
            (
                "timeline",
                "one row per core; each column a span of ticks: a digit or letter is the thread that ran, `·` a switch, `─` idle",
            ),
            (
                "CONTEXT",
                "the selected thread's TCB: pc and 32 registers, live on its core or as saved when it left; one that never ran holds what hart_start built (entry pc, its stack in sp, its argument in a0)",
            ),
            (
                "context switch",
                "save the leaving thread's pc and registers in its TCB, put it at the back of the queue (or mark it blocked / exited), load the next TCB, empty the pipeline and fetch from the new pc",
            ),
            ("switch cost", "ticks the core spends on a switch, running no thread"),
            ("WAIT / RESP / TURN", "ticks in the queue / first run − arrival / finish − arrival"),
            ("Settings", "THREAD SCHEDULING: policy, quantum, switch cost"),
        ]],
        Tab::Docs => vec![vec![
            ("[↑/↓]", "scroll documentation"),
            ("[PgUp/PgDn]", "fast scroll"),
            ("[Tab]", "next docs page"),
            ("[Ctrl+f]", "open search bar (filter by name/desc)"),
            ("[←/→]", "navigate type filter"),
            ("[Space]", "toggle selected type filter / restore All"),
            (
                "[1/2/3/4]",
                "jump to: ISA Reference / Syscalls / Memory Map / Cache Reference",
            ),
            ("[l]", "toggle display language"),
        ]],
        Tab::Pipeline => vec![vec![
            ("[s]", "step one cycle"),
            ("[Space/p] Main", "run / pause toggle"),
            ("[r]", "restart simulation"),
            ("[↑/↓] Main", "scroll gantt chart"),
            ("[PgUp/PgDn] Main", "page scroll gantt chart"),
            ("[Tab]", "switch subtab: Main ↔ Settings"),
            ("Core [[]/]]", "select which core/hart pipeline to inspect"),
            ("[e]", "toggle pipeline enabled"),
            ("[f]", "cycle speed"),
            ("[b]", "cycle branch resolve stage: ID → EX → MEM"),
            ("[↑/↓] Settings", "navigate settings fields"),
            ("[Enter] Settings", "toggle the selected settings row"),
            (
                "Settings",
                "edit bypasses, mode, branch resolve stage and predictor",
            ),
            (
                "Branch Predict",
                "cycles Not-Taken → Always-Taken → BTFNT → 2-bit Dynamic",
            ),
            (
                "BTFNT",
                "backward branches taken, forward branches not taken",
            ),
            ("[Ctrl+e]", "export pipeline config (.pcfg)"),
            ("[Ctrl+l]", "import pipeline config (.pcfg)"),
            ("[Ctrl+r]", "export pipeline results (.pstats / .csv)"),
            ("Hazard Map", "shows RAW / load-use / flush / bypass traces"),
            ("History", "last cycles and per-instruction stage timeline"),
        ]],
        Tab::Settings => vec![vec![
            ("[↑/↓]", "navigate settings"),
            ("[Enter]", "edit CPI field / toggle bool"),
            ("[Esc]", "cancel edit"),
            ("[Tab]", "confirm edit and move to next field"),
            ("[click]", "toggle bool button / start CPI edit"),
            (
                "Run Scope [ALL/FOCUS]",
                "ALL advances all harts; FOCUS advances only observed hart in Run",
            ),
            ("[Ctrl+e]", "export full Settings tab state (.rcfg)"),
            ("[Ctrl+l]", "import full Settings tab state (.rcfg)"),
        ]],
        Tab::Tlb => vec![vec![
            ("[Tab]", "cycle subtabs: walk → tlb → map → stats → config"),
            (
                "walk",
                "the current translation step by step: TLB probe, every PTE read, PA, what the TLB kept",
            ),
            ("tlb", "the TLB as sets × ways; ● installed now, ✓ hit now, number = recency"),
            ("map", "the page table, one column per level, with the selected PTE decoded"),
            ("stats", "hit rate, cycles spent translating, reach, why each miss happened"),
            ("config", "mode, the auto page map and the TLB shape — every change applies at once"),
            ("[g]", "go back to following the current access"),
            ("[←/→]", "walk: step to an older/newer translation (pins it in every view)"),
            ("[v] [1/2/3]", "walk: follow data/fetch/any · show all/misses/faults"),
            ("[/]", "map: type an address and see the path it takes"),
            ("[m] [e]", "config: cycle the mode · edit a number"),
            ("[r/p/f]", "reset / run-pause / speed"),
            ("[s]", "stats: capture a snapshot (↑↓ select, Enter view, d delete)"),
            ("[Ctrl+e/l]", "export / import cache+TLB config (.fcache)"),
            ("[Ctrl+r]", "export results (.fstats/.csv, includes tlb.* section)"),
            (
                "modes",
                "auto: the simulator builds the table and translates even in M-mode · program: real RISC-V",
            ),
        ]],
    }
}

fn centered_rect(width: u16, height: u16, r: Rect) -> Rect {
    layout::centered_rect(width, height, r)
}

pub(crate) fn best_popup_rect(target: Rect, pw: u16, ph: u16, term: Rect) -> Rect {
    let gap = 1;
    let below_y = target.y + target.height + gap;
    if below_y + ph <= term.y + term.height {
        let x = clamp_x(target.x + target.width.saturating_sub(pw), pw, term);
        return Rect::new(x, below_y, pw, ph);
    }

    if target.y >= term.y + ph + gap {
        let x = clamp_x(target.x + target.width.saturating_sub(pw), pw, term);
        return Rect::new(x, target.y - ph - gap, pw, ph);
    }

    centered_rect(pw, ph, term)
}

fn clamp_x(preferred: u16, pw: u16, term: Rect) -> u16 {
    let max_x = (term.x + term.width).saturating_sub(pw);
    preferred.min(max_x).max(term.x)
}
