use super::plan::{Node, Plan, Plus, ROW, SIZE, SMALL};
use super::read::Is;
use super::tree::label;
use crate::desk::ink::Ink;
use crate::desk::view::color;
use thrust_ui::{Color, Icon, Rect, Theme, Ui, mix, with_alpha};

pub struct Pen<'a> {
    pub ui: &'a mut Ui,
    pub origin: [f32; 2],
    pub zoom: f32,
}

pub struct Marks<'a> {
    pub chosen: Option<&'a [usize]>,
    pub over: Option<&'a [usize]>,
    pub lit: &'a [Vec<usize>],
    pub target: Option<&'a str>,
    pub link: Option<Rect>,
    pub locked: bool,
    pub say: &'a dyn Fn(&'static str) -> &'static str,
}

pub fn ink_of(is: Is) -> Color {
    Theme::tint(match is {
        Is::Mind | Is::Use => crate::signs::MINDS,
        Is::When => [246, 164, 62, 255],
        Is::Fork | Is::If | Is::ElseIf | Is::Else => [92, 186, 226, 255],
        Is::Repeat => [122, 198, 112, 255],
        Is::Choose | Is::Want => [170, 142, 255, 255],
        Is::Wait | Is::Deed => [150, 160, 180, 255],
        Is::Rule | Is::Holds => crate::signs::RULES,
        Is::Fails => [240, 112, 100, 255],
        Is::Compares => [190, 150, 255, 255],
        Is::Broken => return Theme::bad(),
    })
}

impl Pen<'_> {
    pub fn point(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.origin[0] + x * self.zoom, self.origin[1] + y * self.zoom]
    }

    pub fn rect(&self, own: Rect) -> Rect {
        let [x, y] = self.point([own.x, own.y]);
        Rect::new(x, y, own.w * self.zoom, own.h * self.zoom)
    }

    fn seen(&self, own: Rect) -> bool {
        let (own, clip) = (self.rect(own), self.ui.draw.clip());
        own.right() > clip.x && own.x < clip.right() && own.bottom() > clip.y && own.y < clip.bottom()
    }

    fn text(&mut self, text: &str, [x, middle]: [f32; 2], size: f32, ink: Color) {
        let place = self.point([x, middle + size * 0.36]);
        self.ui.draw.text(text, place, size * self.zoom, ink);
    }

    fn icon(&mut self, icon: Icon, at: [f32; 2], size: f32, ink: Color) {
        let place = self.point(at);
        self.ui.icon(icon, place, size * self.zoom, ink);
    }

    fn links(&mut self, plan: &Plan, marks: &Marks) {
        for lit in [false, true] {
            for link in &plan.links {
                let own = plan.nodes.get(link.to);
                let is_lit = own.is_some_and(|node| marks.lit.contains(&node.trail));
                if is_lit != lit {
                    continue;
                }
                let path: Vec<_> = link.path.iter().map(|at| self.point(*at)).collect();
                let (ink, wide) = if lit {
                    (Theme::live(), 2.5)
                } else {
                    (mix(Theme::edge(), Theme::faint(), 0.55), 1.5)
                };
                self.ui.draw.path(&path, wide, ink);
            }
        }
    }

    fn rows(&mut self, node: &Node) {
        let ink = ink_of(node.is);
        for row in &node.rows {
            if !row.label.is_empty() {
                let middle = row.place.y + ROW * 0.5;
                self.text(row.label, [node.place.x + 12.0, middle], SMALL, ink);
            }
            if row.open {
                continue;
            }
            for (index, line) in row.lines.iter().enumerate() {
                let middle = row.place.y + (index as f32 + 0.5) * ROW;
                for (text, ink, x) in line {
                    let own = match ink {
                        Ink::Plain if node.is == Is::Mind || node.is == Is::Use => {
                            Theme::tint(crate::signs::MINDS)
                        }
                        ink => color(*ink),
                    };
                    self.text(text.trim_end(), [row.place.x + x, middle], SIZE, own);
                }
            }
        }
    }

    fn wrong(&mut self, node: &Node) {
        let Some((place, lines, severe)) = &node.wrong else {
            return;
        };
        let ink = if *severe { Theme::bad() } else { Theme::warn() };
        let high = place.h / lines.len().max(1) as f32;
        for (index, line) in lines.iter().enumerate() {
            let middle = place.y + (index as f32 + 0.5) * high;
            self.text(line, [place.x, middle], SMALL, ink);
        }
    }

    fn frame(&mut self, node: &Node, marks: &Marks, round: f32) {
        let own = self.rect(node.place);
        let round = round * self.zoom;
        if marks.lit.contains(&node.trail) {
            let wide = with_alpha(Theme::live(), 70);
            self.ui.draw.frame(own.inset(-3.0, -3.0), round + 3.0, 3.0, wide);
            self.ui.draw.frame(own, round, 2.0, Theme::live());
        }
        if let Some((_, _, severe)) = &node.wrong {
            let ink = if *severe { Theme::bad() } else { Theme::warn() };
            self.ui.draw.frame(own, round, 1.5, ink);
        }
        if marks.chosen == Some(&node.trail) {
            self.ui
                .draw
                .frame(own.inset(-1.0, -1.0), round + 1.0, 2.0, Theme::accent());
        }
    }

    fn branch(&mut self, node: &Node, marks: &Marks) {
        if !self.seen(node.place.inset(-6.0, -40.0)) {
            return;
        }
        let ink = ink_of(node.is);
        let own = self.rect(node.place);
        let over = marks.over == Some(&node.trail);
        let bare = label(node.is).is_empty();
        let round = 7.0 * self.zoom;
        let ground = if over { Theme::hover() } else { Theme::raised() };
        let share = if bare { 0.0 } else { 0.10 };
        self.ui.draw.fill(own, round, mix(ground, ink, share));
        let edge = mix(Theme::edge(), ink, if bare { 0.12 } else { 0.45 });
        self.ui.draw.frame(own, round, 1.0, edge);
        if bare {
            let (icon, ink) = match node.is {
                Is::Wait => (Icon::Clock, ink),
                Is::Broken => (Icon::Warning, ink),
                _ if node.own => (Icon::Spark, Theme::tint(crate::signs::MINDS)),
                _ => (Icon::Play, ink),
            };
            let at = [node.place.x + 14.0, node.place.y + 7.0 + ROW * 0.5];
            self.icon(icon, at, 9.5, ink);
        } else {
            let strip = Rect::new(node.place.x, node.place.y + 6.0, 3.0, node.place.h - 12.0);
            let strip = self.rect(strip);
            self.ui.draw.fill(strip, 1.5, ink);
        }
        self.rows(node);
        self.frame(node, marks, 7.0);
        if let Some(number) = node.number {
            let at = [node.place.x - 13.0, node.place.y + 16.0];
            let middle = self.point(at);
            self.ui.draw.dot(middle, 8.5 * self.zoom, ink);
            let text = number.to_string();
            let wide = self.ui.draw.width(&text, SMALL);
            let dark = Theme::on(ink);
            self.text(&text, [at[0] - wide * 0.5, at[1]], SMALL, dark);
        }
        self.wrong(node);
    }

    fn line(&mut self, node: &Node, marks: &Marks) {
        if !self.seen(node.place) {
            return;
        }
        let own = self.rect(node.place);
        if marks.over == Some(&node.trail) {
            self.ui
                .draw
                .fill(own.inset(2.0, 0.0), 5.0, with_alpha(Theme::text(), 14));
        }
        let at = [
            node.place.x + 17.0,
            node.place.y + node.rows[0].place.h.min(ROW) * 0.5 + 3.0,
        ];
        match node.is {
            Is::Holds => self.icon(Icon::Check, at, 9.0, Theme::live()),
            Is::Fails => self.icon(Icon::Cross, at, 8.0, ink_of(node.is)),
            Is::Compares => self.icon(Icon::Weight, at, 10.0, ink_of(node.is)),
            _ => {}
        }
        self.rows(node);
        self.frame(node, marks, 6.0);
        self.wrong(node);
    }

    fn plus(&mut self, plus: &Plus, marks: &Marks) {
        let own = self.rect(plus.place);
        let over = self.ui.over(own);
        let ink = if over { Theme::text() } else { Theme::faint() };
        if over {
            self.ui.draw.fill(own, 7.0 * self.zoom, Theme::raised());
        }
        self.ui.draw.frame(
            own,
            7.0 * self.zoom,
            1.0,
            with_alpha(ink, if over { 255 } else { 110 }),
        );
        let middle = plus.place.y + plus.place.h * 0.5;
        self.icon(Icon::Plus, [plus.place.x + 17.0, middle], 10.0, ink);
        if let Some(words) = plus.words {
            self.text((marks.say)(words), [plus.place.x + 32.0, middle], SMALL, ink);
        }
    }

    pub fn paint(&mut self, plan: &Plan, marks: &Marks) {
        for (place, text) in &plan.bands {
            if self.seen(*place) {
                let middle = place.y + place.h * 0.5;
                self.text(text, [place.x, middle], SIZE, Theme::soft());
            }
        }
        for group in &plan.groups {
            if !self.seen(group.place) {
                continue;
            }
            let own = self.rect(group.place);
            let aimed = marks.target == Some(&group.name);
            self.ui.draw.fill(own, 9.0, Theme::panel());
            let edge = if aimed { Theme::accent() } else { Theme::edge() };
            self.ui.draw.frame(own, 9.0, if aimed { 2.0 } else { 1.0 }, edge);
            let ink = ink_of(Is::Rule);
            let middle = group.place.y + 18.0;
            self.icon(Icon::Rule, [group.place.x + 18.0, middle], 12.0, ink);
            self.text(&group.name, [group.place.x + 32.0, middle], 14.5, Theme::text());
            if !marks.locked {
                let at = [group.place.right() - 18.0, middle];
                let over = self.ui.over(self.rect(group_plus(group.place)));
                let ink = if over { Theme::text() } else { Theme::faint() };
                self.icon(Icon::Plus, at, 11.0, ink);
            }
        }
        for (place, index) in &plan.cards {
            if self.seen(*place) {
                let own = self.rect(*place);
                self.ui.draw.fill(own, 7.0, Theme::raised());
                let strip = Rect::new(own.x, own.y + 6.0, 3.0, own.h - 12.0);
                self.ui.draw.fill(strip, 1.5, ink_of(Is::Rule));
                let mut own = plan.nodes.iter().skip_while(|node| node.trail != [*index]);
                let head = own
                    .next()
                    .filter(|_| own.next().is_some_and(|next| next.trail.len() > 1));
                if let Some(head) = head {
                    let line = Rect::new(place.x + 10.0, head.place.bottom(), place.w - 20.0, 1.0);
                    let line = self.rect(line);
                    self.ui.draw.fill(line, 0.0, Theme::edge());
                }
            }
        }
        self.links(plan, marks);
        for node in &plan.nodes {
            if plan.groups.is_empty() {
                self.branch(node, marks);
            } else {
                self.line(node, marks);
            }
        }
        if let Some(own) = marks.link {
            let line = Rect::new(own.x, own.bottom() - 2.0, own.w, 1.0);
            self.ui.draw.fill(line, 0.0, ink_of(Is::Rule));
        }
        for (place, text) in &plan.notes {
            if self.seen(*place) {
                let own = self.rect(*place);
                let size = SMALL * self.zoom;
                self.ui.draw.label(own, text, size, color(Ink::Note), 0.0);
            }
        }
        for (place, key) in &plan.captions {
            let middle = place.y + place.h * 0.5;
            self.text((marks.say)(key), [place.x, middle], SMALL, Theme::faint());
        }
        if !marks.locked {
            for plus in plan
                .pluses
                .iter()
                .filter(|plus| self.seen(plus.place))
                .collect::<Vec<_>>()
            {
                self.plus(plus, marks);
            }
        }
    }
}

pub fn group_plus(group: Rect) -> Rect {
    Rect::new(group.right() - 32.0, group.y + 4.0, 28.0, 28.0)
}
