use super::super::tree::Read;
use super::speak::{Speaker, each};
use super::syntax::{Choice, Do, Expr, Stat, What};
use super::words::trouble;

impl Speaker<'_> {
    pub(super) fn asks(&self, own: &Stat) -> bool {
        match &own.what {
            Do::Ask(..) => true,
            Do::Set(
                _,
                _,
                Expr {
                    what: What::Call(name, _),
                    ..
                },
            ) => self.is_waiting(name) || (name == "ask" && !self.functions.contains_key("ask")),
            _ => false,
        }
    }

    fn pick(&mut self) -> [String; 2] {
        self.scope.picks += 1;
        ["pick", "once"].map(|name| format!("{name}{}", self.scope.picks))
    }

    pub(super) fn answer(&mut self, value: &Expr) -> Read<String> {
        let What::Call(name, given) = &value.what else {
            return Ok(self.expr(value)?.0);
        };
        let line = value.line;
        if self.is_waiting(name) {
            let mut gives = false;
            if let Some(own) = self.functions.get(name.as_str()) {
                each(&own.body, &mut |own| {
                    gives |= matches!(own.what, Do::Return(Some(_)))
                });
            }
            if !gives {
                let text = format!("`{name}` gives no value back, end it with return 5");
                return trouble(line, text);
            }
            let text = self.call(line, name, given, true)?;
            self.put(line, &format!("{text} "));
            return Ok("kit.gave()".into());
        }
        let [pick, _] = self.pick();
        let ask = self.question(line, given)?;
        self.put(line, &waits(&pick, &ask));
        Ok(pick)
    }

    pub(super) fn choices(&mut self, line: usize, loops: bool, all: &[Choice]) -> Read<()> {
        let [pick, once] = self.pick();
        let (mut texts, mut fits) = (Vec::new(), Vec::new());
        for (place, own) in all.iter().enumerate() {
            texts.push(self.expr(&own.words)?.0);
            let mut needs = Vec::new();
            if own.once {
                needs.push(format!("not kit.has({once}, {})", place + 1));
            }
            if let Some(when) = &own.when {
                needs.push(self.condition(when)?);
            }
            fits.push(if needs.is_empty() {
                "true".into()
            } else {
                format!("({}) and true or false", needs.join(" and "))
            });
        }
        let ask = format!(
            "kit.pick(self, {{ {} }}, {{ {} }})",
            texts.join(", "),
            fits.join(", ")
        );
        if loops {
            self.put(line, &format!("{once} = {{}} while true do"));
            self.enter(1);
        }
        self.put(line, &waits(&pick, &ask));
        for (place, own) in all.iter().enumerate() {
            let word = if place == 0 { "if" } else { "elseif" };
            self.put(own.words.line, &format!("{word} {pick} == {} then", place + 1));
            if own.once {
                self.put(own.words.line, &format!("kit.add({once}, {})", place + 1));
            }
            self.body(&own.body)?;
        }
        if loops {
            self.close("else break end end");
            self.enter(-1);
        } else {
            self.close("end");
        }
        Ok(())
    }
}

fn waits(pick: &str, ask: &str) -> String {
    format!("{pick} = {ask} while {pick} == nil do wait() {pick} = {ask} end")
}
