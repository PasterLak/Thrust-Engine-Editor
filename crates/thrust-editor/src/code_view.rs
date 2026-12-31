use crate::code::{Code, Task};
use crate::desk;
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};

const ROW: f32 = 20.0;

fn line(ui: &mut Ui, rect: Rect, on: bool, text: &str) -> bool {
    let mut rest = rect;
    let clicked = ui.toggle(text, rest.take_left(40.0), on);
    ui.draw.label(rest, text, Theme::SIZE, Theme::text(), 0.0);
    clicked
}

fn side(ui: &mut Ui, code: &mut Code, rect: Rect) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    let mut rest = rect.inset(16.0, 14.0);
    ui.draw.label(
        rest.take_top(20.0),
        code.t("code.title"),
        Theme::SMALL,
        Theme::soft(),
        0.0,
    );
    rest.take_top(10.0);
    ui.draw.label(
        rest.take_top(24.0),
        code.t("code.programs"),
        16.0,
        Theme::text(),
        0.0,
    );
    let mut below = rest.take_bottom(250.0);
    let list = rest;
    if code.looking {
        ui.draw.label(
            list.inset(0.0, 0.0),
            code.t("code.looking"),
            Theme::SIZE,
            Theme::faint(),
            0.0,
        );
    }
    let offset = ui.scroll("programs", list, code.programs.len() as f32 * 32.0);
    ui.draw.push_clip(list);
    let mut chosen = code.settings.program;
    for (index, program) in code.programs.iter().enumerate() {
        let row = Rect::new(list.x, list.y + index as f32 * 32.0 - offset, list.w - 6.0, 30.0);
        let held = ui.touch(id(("program", index)), row);
        if index == code.settings.program {
            ui.draw.fill(row, Theme::RADIUS, with_alpha(Theme::accent(), 46));
        } else if held.over {
            ui.draw.fill(row, Theme::RADIUS, Theme::raised());
        }
        let mut inner = row.inset(10.0, 0.0);
        if program.example {
            ui.draw.label(
                inner.take_right(56.0),
                code.t("code.example"),
                Theme::SMALL,
                Theme::faint(),
                1.0,
            );
        }
        ui.draw
            .label(inner, &program.name, Theme::SIZE, Theme::text(), 0.0);
        if held.clicked {
            chosen = index;
        }
    }
    ui.draw.pop_clip();
    code.settings.program = chosen;
    ui.draw.label(
        below.take_top(22.0),
        code.t("code.arguments"),
        Theme::SMALL,
        Theme::soft(),
        0.0,
    );
    let field = below.take_top(32.0);
    if let Some(text) = ui.text_field("arguments", field, &code.settings.arguments, "--level 1") {
        code.settings.arguments = text;
    }
    below.take_top(10.0);
    if line(
        ui,
        below.take_top(30.0),
        code.settings.release,
        code.t("code.release"),
    ) {
        code.settings.release = !code.settings.release;
    }
    if line(
        ui,
        below.take_top(30.0),
        code.settings.follow,
        code.t("code.follow"),
    ) {
        code.settings.follow = !code.settings.follow;
    }
    below.take_top(10.0);
    if ui.sign_button(
        "open-code",
        below.take_top(32.0),
        Icon::Code,
        code.t("act.code"),
        Tone::Plain,
    ) {
        code.open_first();
    }
    below.take_top(6.0);
    if ui.sign_button(
        "close-code",
        below.take_top(32.0),
        Icon::Leave,
        code.t("act.close"),
        Tone::Quiet,
    ) {
        code.closing = true;
    }
}

fn controls(ui: &mut Ui, code: &mut Code, rect: Rect, now: f64) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    let mut rest = rect.inset(16.0, 10.0);
    let running = code.is_running();
    let idle = code.task.is_none() && !code.programs.is_empty();
    let (text, tone) = if running {
        (code.t("code.stop"), Tone::Live)
    } else {
        (code.t("code.run"), Tone::Main)
    };
    let icon = if running { Icon::Stop } else { Icon::Play };
    let started = ui.take(Typed::Function(5));
    if ui.sign_button("run", rest.take_left(210.0), icon, text, tone) || started {
        if running {
            code.stop();
        } else if idle {
            code.order(Task::Run);
        }
    }
    rest.take_left(8.0);
    if ui.sign_button(
        "only-build",
        rest.take_left(120.0),
        Icon::Hammer,
        code.t("code.build"),
        Tone::Plain,
    ) && idle
    {
        code.order(Task::Build);
    }
    rest.take_left(8.0);
    if ui.sign_button(
        "test",
        rest.take_left(180.0),
        Icon::Check,
        code.t("code.test"),
        Tone::Plain,
    ) && idle
    {
        code.order(Task::Test);
    }
    rest.take_left(16.0);
    if let Some(agent) = &mut code.agent {
        let icon = if agent.paused { Icon::Play } else { Icon::Pause };
        if ui.icon_button("agent-pause", rest.take_left(36.0), icon, Tone::Live, "") {
            agent.pause(!agent.paused);
        }
        rest.take_left(6.0);
        if ui.icon_button("agent-step", rest.take_left(36.0), Icon::Step, Tone::Plain, "") {
            agent.step();
        }
        rest.take_left(10.0);
    }
    let (ink, text) = match code.task {
        Some(task) => {
            let word = match task {
                Task::Check => code.t("code.check"),
                Task::Test => code.t("code.testing"),
                Task::Build | Task::Run => code.t("state.building"),
            };
            (
                Theme::warn(),
                format!("{word}  {:.0} s  {}", now - code.since, code.compiling),
            )
        }
        None if code.failed && code.tests.is_none() => (Theme::bad(), code.t("state.failed").to_owned()),
        None if running => (Theme::live(), code.t("code.running").to_owned()),
        None => (Theme::faint(), code.t("code.idle").to_owned()),
    };
    if let Some((good, bad)) = code.tests {
        let words = format!(
            "{}: {good}   {}: {bad}",
            code.t("code.passed"),
            code.t("code.broken")
        );
        let color = if bad > 0 { Theme::bad() } else { Theme::live() };
        ui.draw
            .label(rest.take_right(220.0), &words, Theme::SIZE, color, 1.0);
    }
    let dot = rest.take_left(16.0);
    ui.draw.dot([dot.x + 5.0, dot.center()[1]], 4.0, ink);
    ui.draw.label(rest, &text, Theme::SIZE, Theme::soft(), 0.0);
}

fn output(ui: &mut Ui, code: &mut Code, rect: Rect) {
    ui.draw.fill(rect, 0.0, Theme::ground());
    let mut rest = rect.inset(16.0, 12.0);
    let note = rest.take_top(20.0);
    ui.draw
        .label(note, code.t("code.note"), Theme::SMALL, Theme::faint(), 0.0);
    if code.is_running() {
        let state = rest.take_top(22.0);
        let text = match &code.agent {
            Some(agent) => format!(
                "{}: {}",
                code.t("code.live"),
                agent.state.get("ok").unwrap_or(&agent.state)
            ),
            None => code.t("code.none").to_owned(),
        };
        ui.draw.label(state, &text, Theme::SMALL, Theme::soft(), 0.0);
    }
    rest.take_top(8.0);
    let mut opened = None;
    for (index, problem) in code.problems.iter().take(12).enumerate() {
        let row = rest.take_top(24.0);
        let held = ui.touch(id(("code-problem", index)), row);
        if held.over {
            ui.draw.fill(row, 4.0, Theme::raised());
        }
        let ink = if problem.severe {
            Theme::bad()
        } else {
            Theme::warn()
        };
        ui.draw.dot([row.x + 7.0, row.center()[1]], 3.5, ink);
        let mut words = row;
        words.take_left(18.0);
        if let Some(file) = &problem.file {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();
            let place = format!("{name}:{}", problem.line);
            let wide = ui.draw.width(&place, Theme::SMALL) + 12.0;
            ui.draw
                .label(words.take_right(wide), &place, Theme::SMALL, Theme::accent(), 1.0);
            if held.clicked {
                opened = Some((file.clone(), problem.line));
            }
        }
        ui.draw.label(
            words,
            &format!("{}  {}", problem.text, problem.detail),
            13.0,
            Theme::text(),
            0.0,
        );
    }
    if let Some((file, line)) = opened {
        code.open_file(&file, line);
    }
    ui.draw.label(
        rest.take_top(26.0),
        code.t("code.output"),
        Theme::SMALL,
        Theme::soft(),
        0.0,
    );
    let content = code.lines.len() as f32 * ROW;
    let offset = ui.scroll_from_end("output", rest, content);
    ui.draw.push_clip(rest);
    let top = rest.y - offset;
    let skipped = (offset / ROW) as usize;
    let seen = (rest.h / ROW) as usize + 2;
    for (index, text) in code.lines.iter().enumerate().skip(skipped).take(seen) {
        let row = Rect::new(rest.x, top + index as f32 * ROW, rest.w - 10.0, ROW);
        let bad = text.contains("error") || text.contains("panicked") || text.contains("FAILED");
        ui.draw.label(
            row,
            text,
            13.0,
            if bad { Theme::bad() } else { Theme::text() },
            0.0,
        );
    }
    ui.draw.pop_clip();
}

pub fn show(ui: &mut Ui, code: &mut Code, now: f64) -> bool {
    let mut rest = ui.screen;
    let bar = rest.take_top(46.0);
    ui.draw.fill(bar, 0.0, Theme::panel());
    let mut head = bar.inset(16.0, 0.0);
    let mark = head.take_left(24.0);
    let [x, y] = [mark.x + 7.0, mark.center()[1]];
    ui.draw.triangle(
        [[x - 7.0, y + 7.0], [x, y - 8.0], [x + 7.0, y + 7.0]],
        Theme::accent(),
    );
    let gear = head.take_right(32.0).inset(0.0, 7.0);
    let hint = format!("{}  Ctrl+,", code.t("set.editor"));
    let set = ui.icon_button("code-settings", gear, Icon::Gear, Tone::Quiet, &hint);
    ui.draw.label(head, &code.name, 15.0, Theme::text(), 0.0);
    ui.draw.fill(
        Rect::new(bar.x, bar.bottom() - 1.0, bar.w, 1.0),
        0.0,
        Theme::edge(),
    );
    let left = rest.take_left(320.0);
    let top = rest.take_top(56.0);
    if code.desk.visible {
        let wide = rest.w * 0.6;
        let place = rest.take_right(wide);
        if let Err(error) = desk::show(ui, &mut code.desk, place, &code.problems, code.language) {
            code.lines.push_back(error.to_string());
        }
    }
    if rest.w > 100.0 {
        output(ui, code, rest);
    }
    controls(ui, code, top, now);
    side(ui, code, left);
    if let Some(act) = crate::question::ask(ui, &mut code.question) {
        code.answered(act);
    }
    set
}
